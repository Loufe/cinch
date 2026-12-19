//! Dense definition IDs index a single parameter array. Checking a
//! signature appends one contiguous range, including for specializations.
use super::*;

// An arrow domain can share a binder with another parameter, either
// directly or through a field of an applied constructor (e.g. List a).
pub(super) struct CallbackInput {
    pub callback: usize,
    pub input: usize,
    pub source: InputType,
}

pub(super) enum InputType {
    Declared(u64),
    Inferred(Source),
}

pub(super) struct Source {
    pub slot: usize,
    pub path: Box<[Projection]>,
}

#[derive(Clone, Copy)]
pub(super) enum Projection {
    Argument(u64, u32),
    FromEnd(u32),
    Tuple(u32),
}

pub(super) struct Signatures {
    pub returned_callbacks: HashMap<u32, usize>,
    pub applied_receivers: HashMap<u32, Vec<usize>>,
    pub origins: HashMap<u32, u32>,
    pub receivers: HashMap<(u32, usize), Vec<Source>>,
    pub outputs: HashMap<(u32, u16), Vec<Source>>,
    pub arguments: HashMap<(u64, u32), u64>,
    pub inputs: HashMap<u32, Vec<CallbackInput>>,
    starts: Vec<u32>,
    lengths: Vec<u32>,
    params: Vec<u64>,
    results: Vec<u64>,
    pub(super) result_args: HashMap<(u32, u16), u64>,
}

impl Signatures {
    pub(super) fn new(count: usize) -> Self {
        Self {
            returned_callbacks: HashMap::new(),
            applied_receivers: HashMap::new(),
            origins: HashMap::new(),
            receivers: HashMap::new(),
            outputs: HashMap::new(),
            arguments: HashMap::new(),
            inputs: HashMap::new(),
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

    pub(super) fn parameters_mut(&mut self, id: u32) -> &mut [u64] {
        let i = id as usize;
        &mut self.params[self.starts[i] as usize..][..self.lengths[i] as usize]
    }

    pub(super) fn result(&self, id: u32, applied: usize) -> Option<u64> {
        let i = id as usize;
        let result = *self.results.get(i)?;
        (result != 0 && self.lengths[i] as usize == applied).then_some(result)
    }

    pub(super) fn set_result(&mut self, id: u32, ty: u64) {
        self.results[id as usize] = ty;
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
        self.origins.insert(id, target);
        let i = target as usize;
        let start = self.starts[i] as usize;
        let count = arity.min(self.lengths[i] as usize);
        let new = self.params.len();
        self.allocate(id, arity, self.results[i]);
        self.params.copy_within(start..start + count, new);
        &mut self.params[new..]
    }

    fn append(&mut self, batch: Batch) {
        for (key, source) in batch.receivers { self.receivers.entry(key).or_default().push(source); }
        for (key, source) in batch.outputs { self.outputs.entry(key).or_default().push(source); }
        self.arguments.extend(batch.facts.arguments);
        for (id, input) in batch.inputs { self.inputs.entry(id).or_default().push(input); }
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
    receivers: Vec<((u32, usize), Source)>,
    outputs: Vec<((u32, u16), Source)>,
    inputs: Vec<(u32, CallbackInput)>,
    result_args: Vec<((u32, u16), u64)>,
    returned_callbacks: Vec<(u32, usize)>,
    applied_receivers: Vec<(u32, usize)>,
    callbacks: Vec<(u32, usize, usize)>,
    rows: Vec<(u32, u32, u32, u64)>,
    params: Vec<u64>,
    facts: Facts,
}

#[derive(Default)]
pub(super) struct Facts {
    pub arguments: HashMap<(u64, u32), u64>,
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

fn domains(ast: &AstSlab, node: usize) -> impl Iterator<Item = (usize, usize)> + '_ {
    std::iter::successors(Some(node), |&n| {
        (ast.tag.get(n) == Some(&AST_TY_ARROW)).then(|| ast.data_b[n] as usize)
    }).take_while(|&n| ast.tag.get(n) == Some(&AST_TY_ARROW))
      .map(|n| ast.data_a[n] as usize).enumerate()
}

// Match a binder within a single signature. The projection is a type
// argument position, independent of how any variant stores the value.
fn sources(scope: &ModuleScope, ast: &AstSlab, tokens: &CpuTokenSlab, signature: usize,
           param: usize, mut emit: impl FnMut(Source)) {
    if ast.tag.get(param) != Some(&AST_TY_VAR) { return; }
    let var = tokens.hash[ast.tok[param] as usize];
    fn visit(scope: &ModuleScope, ast: &AstSlab, tokens: &CpuTokenSlab, var: u64,
             slot: usize, mut node: usize, path: &mut Vec<Projection>, emit: &mut impl FnMut(Source)) {
        match ast.tag.get(node) {
            Some(&AST_TY_VAR) if tokens.hash[ast.tok[node] as usize] == var => {
                emit(Source { slot, path: path.as_slice().into() });
            }
            Some(&AST_TY_TUPLE) => {
                let start = ast.data_a[node] as usize;
                for (i, &item) in ast.extra[start..][..ast.data_b[node] as usize].iter().enumerate() {
                    path.push(Projection::Tuple(i as u32));
                    visit(scope, ast, tokens, var, slot, item as usize, path, emit);
                    path.pop();
                }
            }
            Some(&AST_TY_APP) => {
                let mut head = node;
                let mut count = 0;
                while ast.tag.get(head) == Some(&AST_TY_APP) {
                    count += 1;
                    head = ast.data_a[head] as usize;
                }
                let id = projections::named_type(scope, ast, tokens, head);
                if id.is_none() && ast.tag.get(head) != Some(&AST_TY_VAR) { return; }
                let arity = count;
                while node != head {
                    count -= 1;
                    // In t a, t may already bind leading arguments (Result e).
                    path.push(match id {
                        Some(name) => Projection::Argument(name.class_key(), count),
                        None => Projection::FromEnd(arity - count),
                    });
                    visit(scope, ast, tokens, var, slot, ast.data_b[node] as usize, path, emit);
                    path.pop();
                    node = ast.data_a[node] as usize;
                }
            }
            _ => {}
        }
    }
    let mut path = Vec::new();
    for (slot, arg) in domains(ast, signature) {
        visit(scope, ast, tokens, var, slot, arg, &mut path, &mut emit);
    }
}

fn callback_inputs(slab: &ClassSlab, scope: &ModuleScope, ast: &AstSlab, tokens: &CpuTokenSlab,
                   batch: &mut Batch, id: u32, signature: usize, callback: usize, arg: usize) {
    for (input, param) in domains(ast, arg) {
        if let Some(key) = slab.signature_type(scope, ast, tokens, param, &mut batch.facts) {
            batch.inputs.push((id, CallbackInput { callback, input, source: InputType::Declared(key) }));
        } else {
            sources(scope, ast, tokens, signature, param, |source| {
                batch.inputs.push((id, CallbackInput { callback, input, source: InputType::Inferred(source) }));
            });
        }
    }
}

pub(super) fn collect(slab: &mut ClassSlab, hdr: &HeaderIndex, ast: &AstSlab, tokens: &CpuTokenSlab) {
    // All family equations and module scopes have already been merged.
    // Workers only read them, publishing new facts in declaration order.
    let batches: Vec<_> = ast.mod_decl_ranges.par_iter().map(|&(start, end)| {
        let mut batch = Batch::default();
        for sig in &ast.decl_metas[start as usize..end as usize] {
            // Methods expose the same callback evidence as free functions.
            // Collect it before dictionary selection, while calls still
            // reference the signature member.
            if sig.decl_tag == AST_DECL_SIGNATURE && sig.root_node != NO_NODE {
                let module = sig.mod_id as usize;
                let root = sig.root_node as usize;
                let base = ast.data_a[root] as usize;
                for &child in &ast.extra[base..][..ast.data_b[root] as usize] {
                    let child = child as usize;
                    if ast.tag.get(child) != Some(&AST_DECL_VAL_SIG) { continue; }
                    let name = tokens.hash[ast.tok[child] as usize];
                    let Some(id) = hdr.mod_tables[module].get(name) else { continue };
                    if hdr.defs[id as usize].decl_idx != sig.decl_idx { continue; }
                    let signature = ast.value_type(ast.data_b[child] as usize);
                    for (callback, arg) in domains(ast, signature) {
                        callback_inputs(slab, &hdr.scopes[module], ast, tokens, &mut batch,
                                        id, signature, callback, arg);
                    }
                }
            }
            // Inline and foreign declarations carry their own signature.
            // Their results supply the same receiver evidence as a value
            // signature, even when the primitive lowers to a single word.
            if !matches!(sig.decl_tag, AST_DECL_VAL_SIG | AST_DECL_PRIM | AST_DECL_FOREIGN)
                || sig.sig_node == NO_NODE { continue; }
            let module = sig.mod_id as usize;
            let Some(id) = hdr.mod_tables[module].get(sig.name_hash) else { continue };
            let scope = &hdr.scopes[module];
            let mut node = ast.value_type(sig.sig_node as usize);
            let signature = node;
            let mut output = signature;
            while ast.tag.get(output) == Some(&AST_TY_ARROW) {
                output = ast.data_b[output] as usize;
            }
            let output = ast.computation_result(output);
            let mut result_head = output;
            while ast.tag.get(result_head) == Some(&AST_TY_APP) {
                result_head = ast.data_a[result_head] as usize;
            }
            let start = batch.params.len();
            while ast.tag.get(node) == Some(&AST_TY_ARROW) {
                let arg = ast.data_a[node] as usize;
                // A binder may be visible on a second argument even when
                // its receiver expression has no known type at the call site.
                if ast.tag.get(arg) == Some(&AST_TY_VAR)
                    && constrained(ast, tokens, sig.sig_node as usize, tokens.hash[ast.tok[arg] as usize]) {
                    let receiver = batch.params.len() - start;
                    // A wrapper can forward the constraint without calling
                    // a method itself. Keep its direct receiver available
                    // when specializing calls in the wrapper's body.
                    batch.applied_receivers.push((id, receiver));
                    sources(scope, ast, tokens, signature, arg, |source| {
                        if source.slot != receiver { batch.receivers.push(((id, receiver), source)); }
                    });
                }
                // A constrained type constructor (t a) can be forwarded
                // alongside a closure capturing a separate constraint on a.
                let mut head = arg;
                while ast.tag.get(head) == Some(&AST_TY_APP) {
                    head = ast.data_a[head] as usize;
                }
                if head != arg && ast.tag.get(head) == Some(&AST_TY_VAR)
                    && constrained(ast, tokens, sig.sig_node as usize, tokens.hash[ast.tok[head] as usize]) {
                    batch.applied_receivers.push((id, batch.params.len() - start));
                }
                // A constraint on a type argument (Eq a => List a) also
                // needs specialization when the method consumes a field.
                if head != arg && ast.tag.get(head) == Some(&AST_TY_CON) {
                    let mut part = arg;
                    while part != head {
                        let item = ast.data_b[part] as usize;
                        if ast.tag.get(item) == Some(&AST_TY_VAR)
                            && constrained(ast, tokens, sig.sig_node as usize, tokens.hash[ast.tok[item] as usize])
                            && !domains(ast, signature).any(|(_, mut other)| {
                                // A direct argument or callback result supplies
                                // the binder without a closed container type.
                                while ast.tag.get(other) == Some(&AST_TY_ARROW) {
                                    other = ast.data_b[other] as usize;
                                }
                                ast.tag.get(other) == Some(&AST_TY_VAR)
                                    && tokens.hash[ast.tok[other] as usize] == tokens.hash[ast.tok[item] as usize]
                            }) {
                            batch.applied_receivers.push((id, batch.params.len() - start));
                            break;
                        }
                        part = ast.data_a[part] as usize;
                    }
                }
                let callback = batch.params.len() - start;
                callback_inputs(slab, scope, ast, tokens, &mut batch, id, signature, callback, arg);
                let mut ret = arg;
                let mut arity = 0;
                while ast.tag.get(ret) == Some(&AST_TY_ARROW) {
                    ret = ast.data_b[ret] as usize;
                    arity += 1;
                }
                if ast.tag.get(ret) == Some(&AST_TY_VAR)
                    && constrained(ast, tokens, sig.sig_node as usize, tokens.hash[ast.tok[ret] as usize]) {
                    batch.callbacks.push((id, batch.params.len() - start, arity));
                }
                // A callback returning m b supplies the constructor of a
                // result m a, even when b and a are different.
                if arity > 0 && result_head != output && ast.tag.get(result_head) == Some(&AST_TY_VAR)
                    && ast.tag.get(ret) == Some(&AST_TY_APP) {
                    let mut head = ret;
                    while ast.tag.get(head) == Some(&AST_TY_APP) {
                        head = ast.data_a[head] as usize;
                    }
                    let binder = tokens.hash[ast.tok[result_head] as usize];
                    if ast.tag.get(head) == Some(&AST_TY_VAR) && tokens.hash[ast.tok[head] as usize] == binder
                        && constrained(ast, tokens, sig.sig_node as usize, binder) {
                        let slot = batch.params.len() - start;
                        batch.callbacks.push((id, slot, arity));
                        batch.returned_callbacks.push((id, slot));
                    }
                }
                let key = slab.signature_type(scope, ast, tokens, arg, &mut batch.facts);
                batch.params.push(key.unwrap_or(0));
                node = ast.data_b[node] as usize;
            }
            let mut node = output;
            let result = slab.signature_type(scope, ast, tokens, node, &mut batch.facts);
            // Projection zero denotes the result itself. A bare constrained
            // binder can be recovered from the same argument paths as a
            // constructor's type parameters (numbered from one).
            if ast.tag.get(node) == Some(&AST_TY_VAR)
                && constrained(ast, tokens, sig.sig_node as usize, tokens.hash[ast.tok[node] as usize]) {
                sources(scope, ast, tokens, signature, node, |source| batch.outputs.push(((id, 0), source)));
            }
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
                    sources(scope, ast, tokens, signature, arg, |source| batch.outputs.push(((id, count), source)));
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
        slab.signatures.returned_callbacks.extend(batch.returned_callbacks.drain(..));
        for (id, slot) in batch.applied_receivers.drain(..) {
            slab.signatures.applied_receivers.entry(id).or_default().push(slot);
        }
        for (id, slot, arity) in batch.callbacks.drain(..) {
            slab.callback_params.entry(id).or_default().push((slot, arity));
        }
        slab.applications.extend(batch.facts.applications.drain());
        slab.field_types.extend(batch.facts.fields.drain());
        slab.signatures.append(batch);
    }
}
