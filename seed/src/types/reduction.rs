//! One table per traversal of an immutable substitution. In particular a
//! rollback can reuse metavariable numbers without inheriting old answers.
use super::{HashMap, Interned, Ty};
use std::cell::{Cell, RefCell};

enum State<T> {
    Active,
    Blocked,
    Answer(T),
}

struct Entry<T> {
    args: Vec<Ty>,
    fuel: u32,
    substituting: bool,
    answer: State<T>,
}

pub(super) struct FamilyTable<T> {
    by_head: RefCell<HashMap<Interned, Vec<Entry<T>>>>,
    blocked: Cell<usize>,
}

impl<T: Clone> FamilyTable<T> {
    pub(super) fn new() -> Self {
        Self {
            by_head: RefCell::new(HashMap::new()),
            blocked: Cell::new(0),
        }
    }

    pub(super) fn reduce(
        &self,
        name: &Interned,
        args: &[Ty],
        fuel: u32,
        substituting: bool,
        stuck: impl Fn() -> T,
        step: impl FnOnce() -> T,
    ) -> T {
        // Equality includes rigid variables, repeated slots, indices and rows.
        // Never hold the dynamic borrow while evaluating a recursive RHS.
        let slot = {
            let mut heads = self.by_head.borrow_mut();
            let bucket = heads.entry(*name).or_default();
            for entry in bucket.iter().rev() {
                if entry.substituting != substituting || entry.args != args {
                    continue;
                }
                match &entry.answer {
                    State::Answer(answer) if entry.fuel == fuel => return answer.clone(),
                    State::Blocked if entry.fuel != fuel => continue,
                    State::Answer(_) => continue,
                    State::Active | State::Blocked => {
                        self.blocked.set(self.blocked.get() + 1);
                        return stuck();
                    }
                }
            }
            if fuel == 0 {
                self.blocked.set(self.blocked.get() + 1);
                return stuck();
            }
            bucket.push(Entry {
                args: args.to_vec(),
                fuel,
                substituting,
                answer: State::Active,
            });
            bucket.len() - 1
        };
        let before = self.blocked.get();
        let value = step();
        let mut heads = self.by_head.borrow_mut();
        let bucket = heads.get_mut(name).unwrap();
        if self.blocked.get() != before {
            // A recursive branch never publishes a partially expanded type.
            bucket[slot].answer = State::Blocked;
            return stuck();
        }
        bucket[slot].answer = State::Answer(value.clone());
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{ITerm, IdxOp, TypeFamilyRhs, TypeFamilyRule, TypeFamilyRuleSet, Unifier};

    fn rule(name: &str, rhs: TypeFamilyRhs) -> TypeFamilyRuleSet {
        TypeFamilyRuleSet {
            identity: name.into(),
            arity: 1,
            closed: true,
            returns_idx: matches!(&rhs, TypeFamilyRhs::Idx(_)),
            rules: vec![TypeFamilyRule {
                pat_vars: vec!["a".into()],
                lhs_args: vec![Ty::Param("a".into())],
                rhs,
            }],
        }
    }

    #[test]
    fn polymorphic_diamond_reuses_a_single_family_answer_and_stops_cycles() {
        let mut u = Unifier::new();
        let app = |name: &str, ty| Ty::Adt(name.into(), vec![ty]);
        let a = Ty::Param("a".into());
        u.register_type_family(rule("Leaf", TypeFamilyRhs::Type(a.clone())));
        let leaf = app("Leaf", a.clone());
        u.register_type_family(rule(
            "Fork",
            TypeFamilyRhs::Type(Ty::Tuple(vec![leaf.clone(), leaf])),
        ));
        let table = FamilyTable::new();
        assert_eq!(
            u.zonk_in(&app("Fork", Ty::Bool), None, 64, &table),
            Ty::Tuple(vec![Ty::Bool, Ty::Bool])
        );
        assert_eq!(table.by_head.borrow()[&Interned::from("Leaf")].len(), 1);
        u.register_type_family(rule("Leaf", TypeFamilyRhs::Type(app("Fork", a))));
        let cycle = app("Fork", Ty::Int);
        assert_eq!(u.zonk(&cycle), cycle);
    }

    #[test]
    fn index_family_diamond_and_mutual_cycle() {
        let mut u = Unifier::new();
        let a = Ty::Param("a".into());
        let index = |name: &str, ty| ITerm::TyFamily(name.into(), vec![ty]);
        let value = index("Value", a.clone());
        u.register_type_family(rule("Value", TypeFamilyRhs::Idx(ITerm::num(3))));
        u.register_type_family(rule(
            "Sum",
            TypeFamilyRhs::Idx(ITerm::Bin(
                IdxOp::Add,
                Box::new(value.clone()),
                Box::new(value),
            )),
        ));
        let root = index("Sum", Ty::Bool);
        assert_eq!(u.resolve_idx(&root), ITerm::num(6));
        u.register_type_family(rule("Value", TypeFamilyRhs::Idx(index("Sum", a))));
        assert_eq!(u.resolve_idx(&root), root);
    }
}
