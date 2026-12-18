//! Flat family patterns in the Stage 4 inventory. Exact chains use the
//! precomputed SoA table. Variable rules are instantiated only on demand.
use super::*;
use std::sync::RwLock;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Term {
    head: u64,
    args: [u64; 4],
    arity: u8,
}

impl Term {
    fn new(head: u64, args: &[u64]) -> Option<Self> {
        if head == 0 || args.len() > 4 || args.contains(&0) {
            return None;
        }
        let mut term = Self {
            head,
            args: [0; 4],
            arity: args.len() as u8,
        };
        term.args[..args.len()].copy_from_slice(args);
        Some(term)
    }

    fn inputs(&self) -> &[u64] {
        &self.args[..self.arity as usize]
    }
}

// A lowercase RHS name must occur on the LHS. Reject nested or oversized
// patterns instead of treating a shape hash as a binding.
pub(super) fn family_equation(
    tokens: &CpuTokenSlab,
    start: usize,
    eq: usize,
    end: usize,
    mod_id: u32,
) -> Option<TypeFamilyEq> {
    if eq <= start
        || end <= eq + 1
        || eq - start > 5
        || end - eq > 6
        || tokens.kind[start] != TOK_CON
    {
        return None;
    }
    let mut rule = TypeFamilyEq {
        fam_hash: tokens.hash[start],
        lhs_arity: (eq - start - 1) as u8,
        rhs_hash: tokens.hash[eq + 1],
        rhs_arity: (end - eq - 2) as u8,
        mod_id,
        ..Default::default()
    };
    for (i, p) in (start + 1..eq).enumerate() {
        match tokens.kind[p] {
            TOK_VAR => rule.lhs_vars |= 1 << i,
            TOK_CON => (),
            _ => return None,
        }
        rule.lhs_hashes[i] = tokens.hash[p];
    }
    for (i, p) in (eq + 1..end).enumerate() {
        match tokens.kind[p] {
            TOK_VAR => {
                if i == 0 && rule.rhs_arity != 0 {
                    return None;
                }
                let slot = (0..rule.lhs_arity as usize).find(|&j| {
                    rule.lhs_vars & (1 << j) != 0 && rule.lhs_hashes[j] == tokens.hash[p]
                })?;
                rule.rhs_bindings[i] = slot as u8 + 1;
            }
            TOK_CON => (),
            _ => return None,
        }
        if i != 0 {
            rule.rhs_args[i - 1] = tokens.hash[p];
        }
    }
    Some(rule)
}

impl TypeFamilyEq {
    fn instantiate(&self, term: Term) -> Option<Term> {
        if self.lhs_arity != term.arity {
            return None;
        }
        for (i, &arg) in term.inputs().iter().enumerate() {
            if self.lhs_vars & (1 << i) == 0 {
                if self.lhs_hashes[i] != arg {
                    return None;
                }
            } else if (0..i)
                .any(|j| self.lhs_hashes[j] == self.lhs_hashes[i] && term.args[j] != arg)
            {
                return None;
            }
        }
        let mut out = Term {
            head: self.rhs_hash,
            args: self.rhs_args,
            arity: self.rhs_arity,
        };
        for (dst, slot) in std::iter::once(&mut out.head)
            .chain(&mut out.args)
            .zip(self.rhs_bindings)
        {
            if slot != 0 {
                *dst = term.args[slot as usize - 1];
            }
        }
        Some(out)
    }
}

#[derive(Default)]
pub(super) struct Patterns {
    pub(super) by_head: HashMap<u64, Vec<TypeFamilyEq>>,
    answers: RwLock<HashMap<Term, Option<u64>>>,
}

impl ClassSlab {
    pub(super) fn nominal_type(
        &self,
        ast: &AstSlab,
        tokens: &CpuTokenSlab,
        mut node: usize,
    ) -> Option<u64> {
        let mut args = [0; 4];
        let mut start = args.len();
        while ast.tag.get(node) == Some(&AST_TY_APP) {
            let input = ast.data_b[node] as usize;
            if start == 0 || ast.tag.get(input) != Some(&AST_TY_CON) {
                return None;
            }
            start -= 1;
            args[start] = tokens.hash[ast.tok[input] as usize];
            node = ast.data_a[node] as usize;
        }
        if ast.tag.get(node) != Some(&AST_TY_CON) {
            return None;
        }
        let head = tokens.hash[ast.tok[node] as usize];
        if start == args.len()
            && equation(&self.type_family_eqs, &self.tf_reduce_map, head, &[]).is_none()
        {
            return Some(head);
        }
        self.reduce_type_family(head, &args[start..])
    }

    fn exact_end(&self, id: u32, head: u64) -> Option<Term> {
        let answer = self.family_answers.lookup(id as u64, head)?;
        if answer.status != DICT_STATUS_SOLVED {
            return None;
        }
        let eq = &self.type_family_eqs[answer.inst_id as usize];
        Term::new(eq.rhs_hash, &eq.rhs_args[..eq.rhs_arity as usize])
    }

    pub fn reduce_type_family(&self, head: u64, args: &[u64]) -> Option<u64> {
        let mut term = Term::new(head, args)?;
        let patterns = &self.patterns;
        if let Some(id) = equation(&self.type_family_eqs, &self.tf_reduce_map, head, args) {
            term = self.exact_end(id, head)?;
            if !patterns.by_head.contains_key(&term.head) {
                return (term.arity == 0).then_some(term.head);
            }
        } else if !patterns.by_head.contains_key(&head) {
            return None;
        }

        // Immutable inventory. Hold no locks while matching, and publish
        // only after the whole path reaches a normal form or a cycle.
        let mut path = Vec::new();
        let mut active = SoaActiveStack::default();
        let answer = loop {
            if let Some(&known) = patterns.answers.read().unwrap().get(&term) {
                break known;
            }
            let key = tf_key(term.head, term.inputs());
            if active.contains(key, term.head) && path.contains(&term) {
                break None;
            }
            active.push(key, term.head);
            path.push(term);
            if let Some(id) = equation(
                &self.type_family_eqs,
                &self.tf_reduce_map,
                term.head,
                term.inputs(),
            ) {
                let Some(next) = self.exact_end(id, term.head) else {
                    break None;
                };
                term = next;
            } else if let Some(rules) = patterns.by_head.get(&term.head) {
                let mut candidates = rules.iter().filter_map(|r| r.instantiate(term));
                let Some(next) = candidates.next() else {
                    break None;
                };
                if candidates.any(|other| other != next) {
                    break None;
                }
                term = next;
            } else {
                path.pop(); // a terminal constructor is not itself a family
                break (term.arity == 0).then_some(term.head);
            }
        };
        let mut answers = patterns.answers.write().unwrap();
        for goal in path {
            answers.insert(goal, answer);
        }
        answer
    }
}
