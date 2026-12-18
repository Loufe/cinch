//! Dense definition IDs index a single parameter array. Checking a
//! signature appends one contiguous range, including for specializations.
use super::*;

pub(super) struct Signatures {
    starts: Vec<u32>,
    lengths: Vec<u32>,
    params: Vec<u64>,
    results: Vec<u64>,
    pub(super) result_args: HashMap<(u32, u16), u64>,
}

impl Signatures {
    pub(super) fn new(count: usize) -> Self {
        Self {
            starts: vec![0; count],
            lengths: vec![0; count],
            params: Vec::with_capacity(count),
            results: vec![0; count],
            result_args: HashMap::new(),
        }
    }

    pub(super) fn parameters(&self, id: u32) -> &[u64] {
        let i = id as usize;
        let Some(&start) = self.starts.get(i) else { return &[] };
        &self.params[start as usize..][..self.lengths[i] as usize]
    }

    pub(super) fn result(&self, id: u32, applied: usize) -> Option<u64> {
        let i = id as usize;
        let result = *self.results.get(i)?;
        (result != 0 && self.lengths[i] as usize == applied).then_some(result)
    }

    pub(super) fn allocate(&mut self, id: u32, count: usize, result: u64) -> &mut [u64] {
        let i = id as usize;
        if i >= self.starts.len() {
            self.starts.resize(i + 1, 0);
            self.lengths.resize(i + 1, 0);
            self.results.resize(i + 1, 0);
        }
        let start = self.params.len();
        self.starts[i] = start as u32;
        self.lengths[i] = count as u32;
        self.results[i] = result;
        self.params.resize(start + count, 0);
        &mut self.params[start..]
    }

    pub(super) fn specialize(&mut self, target: u32, id: u32, arity: usize) -> &mut [u64] {
        let i = target as usize;
        let start = self.starts[i] as usize;
        let count = arity.min(self.lengths[i] as usize);
        let new = self.params.len();
        self.allocate(id, arity, self.results[i]);
        self.params.copy_within(start..start + count, new);
        &mut self.params[new..]
    }

    fn append(&mut self, batch: Batch) {
        self.result_args.extend(batch.result_args);
        let base = self.params.len() as u32;
        self.params.extend_from_slice(&batch.params);
        for (id, offset, length, result) in batch.rows {
            let i = id as usize;
            self.starts[i] = base + offset;
            self.lengths[i] = length;
            self.results[i] = result;
        }
    }
}

#[derive(Default)]
struct Batch {
    result_args: Vec<((u32, u16), u64)>,
    callbacks: Vec<(u32, usize, usize)>,
    rows: Vec<(u32, u32, u32, u64)>,
    params: Vec<u64>,
    facts: Facts,
}

#[derive(Default)]
pub(super) struct Facts {
    pub applications: HashMap<u64, (u64, usize)>,
    pub fields: HashMap<(u64, u32), u64>,
}

// A callback returning a constrained variable can supply evidence for
// that constraint even when the value is only produced in a lifted body.
fn constrained(ast: &AstSlab, tokens: &CpuTokenSlab, node: usize, var: u64) -> bool {
    match ast.tag.get(node) {
        Some(&AST_TY_FORALL) => constrained(ast, tokens, ast.data_b[node] as usize, var),
        Some(&AST_TY_USING) => constrained(ast, tokens, ast.data_b[node] as usize, var),
        Some(&AST_TY_TUPLE) => {
            let start = ast.data_a[node] as usize;
            ast.extra[start..start + ast.data_b[node] as usize].iter()
                .any(|&item| constrained(ast, tokens, item as usize, var))
        }
        Some(&AST_TY_APP) => {
            let arg = ast.data_b[node] as usize;
            (ast.tag.get(arg) == Some(&AST_TY_VAR) && tokens.hash[ast.tok[arg] as usize] == var)
                || constrained(ast, tokens, ast.data_a[node] as usize, var)
        }
        _ => false,
    }
}

pub(super) fn collect(slab: &mut ClassSlab, hdr: &HeaderIndex, ast: &AstSlab, tokens: &CpuTokenSlab) {
    // All family equations and module scopes have already been merged.
    // Workers only read them, publishing new facts in declaration order.
    let batches: Vec<_> = ast.mod_decl_ranges.par_iter().map(|&(start, end)| {
        let mut batch = Batch::default();
        for sig in &ast.decl_metas[start as usize..end as usize] {
            if sig.decl_tag != AST_DECL_VAL_SIG { continue; }
            let module = sig.mod_id as usize;
            let Some(id) = hdr.mod_tables[module].get(sig.name_hash) else { continue };
            let scope = &hdr.scopes[module];
            let mut node = ast.value_type(sig.sig_node as usize);
            let start = batch.params.len();
            while ast.tag.get(node) == Some(&AST_TY_ARROW) {
                let arg = ast.data_a[node] as usize;
                let mut ret = arg;
                let mut arity = 0;
                while ast.tag.get(ret) == Some(&AST_TY_ARROW) {
                    ret = ast.data_b[ret] as usize;
                    arity += 1;
                }
                if arity > 0 && ast.tag.get(ret) == Some(&AST_TY_VAR)
                    && constrained(ast, tokens, sig.sig_node as usize, tokens.hash[ast.tok[ret] as usize]) {
                    batch.callbacks.push((id, batch.params.len() - start, arity));
                }
                let key = slab.signature_type(scope, ast, tokens, arg, &mut batch.facts);
                batch.params.push(key.unwrap_or(0));
                node = ast.data_b[node] as usize;
            }
            let result = slab.signature_type(scope, ast, tokens, node, &mut batch.facts);
            // A constructor can pick out a single type parameter even
            // when the complete application is open or has nested arguments.
            let mut head = node;
            let mut count = 0u16;
            while ast.tag.get(head) == Some(&AST_TY_APP) {
                count += 1;
                head = ast.data_a[head] as usize;
            }
            if count > 0 && ast.tag.get(head) == Some(&AST_TY_CON)
                && slab.constructor_fields.contains_key(&scope.key(tokens.hash[ast.tok[head] as usize])) {
                while count > 0 {
                    let arg = ast.data_b[node] as usize;
                    if let Some(ty) = slab.signature_type(scope, ast, tokens, arg, &mut batch.facts) {
                        batch.result_args.push(((id, count), ty));
                    }
                    node = ast.data_a[node] as usize;
                    count -= 1;
                }
            }
            batch.rows.push((id, start as u32, (batch.params.len() - start) as u32, result.unwrap_or(0)));
        }
        batch
    }).collect();
    slab.signatures.params.reserve(batches.iter().map(|b| b.params.len()).sum());
    for mut batch in batches {
        for (id, slot, arity) in batch.callbacks.drain(..) {
            slab.callback_params.entry(id).or_default().push((slot, arity));
        }
        slab.applications.extend(batch.facts.applications.drain());
        slab.field_types.extend(batch.facts.fields.drain());
        slab.signatures.append(batch);
    }
}
