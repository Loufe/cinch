//! Check one trip through the original and proposed worker, using symbolic
//! arguments. Every opaque operation gets a distinct reply. The only cut
//! is a tail call with the original frame reconstructed on the worker side.
use super::*;
use crate::core::core_eq;

type Env = HashMap<LocalId, Core>;

pub(super) struct Relation<'a> {
    pub defs: &'a HashMap<String, &'a FnDef>,
    pub tables: &'a Tables,
    pub original: &'a FnDef,
    pub types: &'a [Class],
    pub worker: &'a FnDef,
    pub fixed: &'a [Core],
    pub split: Option<&'a (GlobalId, Vec<Class>, Vec<Class>)>,
}

enum Cut {
    Unknown,
    Fork(Core),
    Jump(Vec<Core>),
}
type ResultOf<T> = Result<T, Cut>;

fn equal(xs: &[Core], ys: &[Core]) -> bool {
    xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| core_eq(x, y))
}

impl Relation<'_> {
    fn decode(&self, args: &[Core]) -> Option<Vec<Core>> {
        if args.len() != self.worker.params.len() {
            return None;
        }
        let mut frame = self.fixed.to_vec();
        if let Some((id, ts, layout)) = self.split {
            let i = args.len().checked_sub(layout.len())?;
            frame.extend_from_slice(&args[..i]);
            frame.push(Core::App(
                Box::new(Core::Ctor(id.clone(), ts.clone())),
                args[i..].to_vec(),
            ));
        } else {
            frame.extend_from_slice(args);
        }
        (frame.len() == self.original.params.len()).then_some(frame)
    }

    fn static_value(&self, term: &Core, known: &mut HashSet<GlobalId>) -> bool {
        let (head, args) = match term {
            Core::Unit => return true,
            Core::App(h, args) => (&**h, args.as_slice()),
            _ => (term, &[][..]),
        };
        let Core::Global(id, ts) = head else {
            return false;
        };
        let Some(f) = self.defs.get(id.0.as_str()) else {
            return false;
        };
        known.insert(id.clone());
        ts.iter().all(|c| !c.is_param())
            && args.len() < f.params.len()
            && (if args.is_empty() {
                f.meta.no_evidence_yield && !core_has_ev_or_bubble(&f.body)
            } else {
                args.iter()
                    .all(|a| !matches!(a, Core::Unit) && self.static_value(a, known))
            })
    }

    // Factory expansion is legal only for a strict, linear forwarding
    // of the actuals. Comparing just the final values would miss reordering.
    fn init(&self, original: &Core, decoded: &Core) -> bool {
        if core_eq(original, decoded) {
            return true;
        }
        let (Core::App(f, args), Core::App(tag, fields)) = (original, decoded) else {
            return false;
        };
        let Core::Global(id, classes) = &**f else {
            return false;
        };
        let Some(d) = self.defs.get(id.0.as_str()) else {
            return false;
        };
        if d.params.len() != args.len() || d.prim.is_some() || d.meta.prim_body || d.ctor.is_some()
        {
            return false;
        }
        let mut body = d.body.clone();
        crate::core::subst_classes(&mut body, classes);
        let Core::App(head, template) = body else {
            return false;
        };
        if !matches!(&*head, Core::Ctor(..))
            || !core_eq(&head, tag)
            || template.len() != fields.len()
        {
            return false;
        }
        let mut next = 0;
        for (x, y) in template.iter().zip(fields) {
            match x {
                Core::Var(i) if i.0 == next && args.get(next).is_some_and(|a| core_eq(a, y)) => {
                    next += 1
                }
                Core::ConstBig { .. } | Core::Ctor(..) if core_eq(x, y) => {}
                Core::App(h, xs)
                    if xs.is_empty() && matches!(&**h, Core::Ctor(..)) && core_eq(x, y) => {}
                _ => return false,
            }
        }
        next == args.len()
    }

    pub fn validates(&self, args: &[Core], inputs: &[Core]) -> bool {
        let mut known = HashSet::new();
        if !self.fixed.iter().all(|x| self.static_value(x, &mut known)) {
            return false;
        }
        let Some(entry) = self.decode(inputs) else {
            return false;
        };
        let (Some((last, xs)), Some((state, ys))) = (args.split_last(), entry.split_last()) else {
            return false;
        };
        if !equal(xs, ys) || !self.init(last, state) {
            return false;
        }
        let mut layout: Vec<_> = self
            .original
            .repr
            .params
            .iter()
            .skip(self.fixed.len())
            .map(|c| c.subst(self.types))
            .collect();
        if let Some((id, ts, fields)) = self.split {
            let Some(d) = self.defs.get(id.0.as_str()) else {
                return false;
            };
            if is_identity_bearing(&id.0)
                || !d
                    .repr
                    .fields
                    .iter()
                    .map(|c| c.subst(ts))
                    .eq(fields.iter().copied())
            {
                return false;
            }
            layout.pop();
            layout.extend_from_slice(fields);
        }
        if layout != self.worker.repr.params
            || self.original.repr.result.map(|c| c.subst(self.types)) != self.worker.repr.result
        {
            return false;
        }
        let vars: Vec<_> = (0..inputs.len()).map(|i| Core::Var(LocalId(i))).collect();
        let Some(frame) = self.decode(&vars) else {
            return false;
        };
        let mut paths = vec![vec![]];
        let mut budget = 32768usize;
        while let Some(mut path) = paths.pop() {
            let run = |f: &FnDef, ts: &[Class], values: &[Core], fuel: &mut usize| {
                let mut m = Machine {
                    rel: self,
                    known: &known,
                    choices: path.iter(),
                    log: vec![],
                    fuel,
                    terminal: false,
                    guarded: false,
                };
                let result = m.body(f, ts, values, true);
                (m.log, result)
            };
            let (left, a) = run(self.original, self.types, &frame, &mut budget);
            let (right, b) = run(self.worker, &[], &vars, &mut budget);
            if !equal(&left, &right) {
                return false;
            }
            match (a, b) {
                (Ok(x), Ok(y)) if core_eq(&x, &y) => {}
                (Err(Cut::Jump(x)), Err(Cut::Jump(y))) if equal(&x, &y) => {}
                (Err(Cut::Fork(x)), Err(Cut::Fork(y))) if core_eq(&x, &y) && path.len() < 9 => {
                    path.push(false);
                    paths.push(path.clone());
                    *path.last_mut().unwrap() = true;
                    paths.push(path);
                }
                _ => return false,
            }
        }
        true
    }
}

struct Machine<'a, 'b> {
    rel: &'a Relation<'b>,
    known: &'a HashSet<GlobalId>,
    choices: std::slice::Iter<'a, bool>,
    log: Vec<Core>,
    fuel: &'a mut usize,
    terminal: bool,
    guarded: bool,
}

impl Machine<'_, '_> {
    fn body(&mut self, f: &FnDef, ts: &[Class], args: &[Core], tail: bool) -> ResultOf<Core> {
        if args.len() != f.params.len() || f.prim.is_some() || f.meta.prim_body || f.ctor.is_some()
        {
            return Err(Cut::Unknown);
        }
        let env = args
            .iter()
            .cloned()
            .enumerate()
            .map(|(i, x)| (LocalId(i), x))
            .collect();
        let mut body = f.body.clone();
        crate::core::subst_classes(&mut body, ts);
        // The lowering pass certifies non-yielding leaves. Otherwise
        // propagate the obligation through every inlined computation.
        let guarded = self.guarded;
        if f.meta.no_evidence_yield && !core_has_ev_or_bubble(&body) {
            self.guarded = false;
        }
        let result = self.eval(&body, &env, tail);
        self.guarded = guarded;
        result
    }

    // lower_ev gives any suspending operand its own check. Only a
    // tail result may pass suspension through to the enclosing guard.
    fn operand(&mut self, term: &Core, env: &Env) -> ResultOf<Core> {
        let guarded = self.guarded;
        self.guarded = false;
        let result = self.eval(term, env, false);
        self.guarded = guarded;
        result
    }

    #[crate::grows_stack]
    fn eval(&mut self, term: &Core, env: &Env, tail: bool) -> ResultOf<Core> {
        *self.fuel = self.fuel.checked_sub(1).ok_or(Cut::Unknown)?;
        match term {
            Core::Var(v) => env.get(v).cloned().ok_or(Cut::Unknown),
            Core::Int(_)
            | Core::ConstBig { .. }
            | Core::ConstString { .. }
            | Core::Bool(_)
            | Core::Unit
            | Core::Ctor(..)
            | Core::Global(..)
            | Core::Prim(_) => Ok(term.clone()),
            Core::InstDict(_, subs, _) if subs.is_empty() => Ok(term.clone()),
            Core::DictProj(d, i, s, c) => Ok(Core::DictProj(
                Box::new(self.operand(d, env)?),
                *i,
                s.clone(),
                *c,
            )),
            Core::Let(v, _, rhs, body) => {
                // After a checked, non-suspending call evidence lowering
                // takes its ordinary arm. Never look through a handler.
                let direct = closed_loop::fallthrough(*v, body);
                let rest = direct.unwrap_or(body);
                let pass = matches!(rest, Core::Var(x) if x == v);
                let guarded = self.guarded;
                self.guarded = direct.is_some() || (guarded && pass);
                let value = self.eval(rhs, env, tail && pass)?;
                self.guarded = guarded;
                let mut next = env.clone();
                next.insert(*v, value);
                self.eval(rest, &next, tail)
            }
            Core::If(test, y, n) => {
                let c = self.operand(test, env)?;
                let Some(choice) = self.choices.next() else {
                    return Err(Cut::Fork(c));
                };
                self.eval(if *choice { &y.body } else { &n.body }, env, tail)
            }
            Core::Case { scrut, alts } => {
                let value = self.operand(pipeline::logical_scrutinee(scrut), env)?;
                let (head, fields) = match &value {
                    Core::App(h, xs) => (&**h, xs.as_slice()),
                    _ => (&value, &[][..]),
                };
                let Core::Ctor(id, _) = head else {
                    return Err(Cut::Unknown);
                };
                let &(tag, n) = self
                    .rel
                    .tables
                    .ctors
                    .get(id.0.as_str())
                    .ok_or(Cut::Unknown)?;
                if n != fields.len() {
                    return Err(Cut::Unknown);
                }
                for alt in alts {
                    let CPat::Con {
                        tag: other,
                        fields: binders,
                        ..
                    } = &alt.pat
                    else {
                        return Err(Cut::Unknown);
                    };
                    if *other != tag {
                        continue;
                    }
                    if binders.len() != n {
                        return Err(Cut::Unknown);
                    }
                    let mut next = env.clone();
                    next.extend(binders.iter().copied().zip(fields.iter().cloned()));
                    return self.eval(&alt.body, &next, tail);
                }
                Err(Cut::Unknown)
            }
            Core::App(h, args) => {
                let fun = self.operand(h, env)?;
                let (head, mut xs) = match fun {
                    Core::App(h, saved) => (*h, saved),
                    _ => (fun, vec![]),
                };
                for x in args {
                    xs.push(self.operand(x, env)?);
                }
                match &head {
                    Core::Ctor(..) => return Ok(Core::App(Box::new(head), xs)),
                    Core::Global(id, ts)
                        if id == &self.rel.worker.id || id == &self.rel.original.id =>
                    {
                        if !tail || self.terminal {
                            return Err(Cut::Unknown);
                        }
                        if id == &self.rel.worker.id {
                            if !ts.is_empty() {
                                return Err(Cut::Unknown);
                            }
                            return Err(Cut::Jump(self.rel.decode(&xs).ok_or(Cut::Unknown)?));
                        }
                        if ts != self.rel.types {
                            return Err(Cut::Unknown);
                        }
                        let terminal = xs.last().is_some_and(|x| match x {
                            Core::Ctor(..) => true,
                            Core::App(h, a) => a.is_empty() && matches!(&**h, Core::Ctor(..)),
                            _ => false,
                        });
                        if self.rel.split.is_some() && terminal {
                            self.terminal = true;
                            return self.body(self.rel.original, ts, &xs, true);
                        }
                        return Err(Cut::Jump(xs));
                    }
                    Core::Global(id, ts) => {
                        if let Some(d) = self.rel.defs.get(id.0.as_str()) {
                            if xs.len() < d.params.len() {
                                return Ok(Core::App(Box::new(head), xs));
                            }
                            if self.known.contains(id) || d.meta.ev_continuation {
                                return self.body(d, ts, &xs, tail);
                            }
                        }
                    }
                    Core::Prim(PrimOp::Ev { .. }) => return Err(Cut::Unknown),
                    Core::Prim(_) | Core::DictProj(..) => {}
                    _ => return Err(Cut::Unknown),
                }
                if self.guarded {
                    match &head {
                        Core::Prim(_) => {}
                        Core::Global(id, _)
                            if self
                                .rel
                                .defs
                                .get(id.0.as_str())
                                .is_some_and(|f| f.meta.no_evidence_yield) => {}
                        _ => return Err(Cut::Unknown),
                    }
                }
                self.log.push(Core::App(Box::new(head), xs));
                Ok(Core::Var(LocalId(
                    self.rel.worker.params.len() + self.log.len(),
                )))
            }
            _ => Err(Cut::Unknown),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{CBranch, UnitRepr};

    fn function(name: &str, body: Core) -> FnDef {
        FnDef {
            id: GlobalId(name.to_owned().into()),
            params: vec!["x".into(), "y".into()],
            repr: UnitRepr {
                params: vec![Class::Raw; 2],
                result: Some(Class::Raw),
                ..Default::default()
            },
            body,
            ctor: None,
            prim: None,
            hints: Default::default(),
            meta: Default::default(),
        }
    }

    fn call(name: &str, args: Vec<Core>) -> Core {
        Core::App(
            Box::new(Core::Global(GlobalId(name.to_owned().into()), vec![])),
            args,
        )
    }
    fn trip(name: &str, first: &str, second: &str, result: usize, edge: usize) -> Core {
        let var = |n| Core::Var(LocalId(n));
        let next = call(name, vec![var(edge), var(3)]);
        let branch = Core::If(
            Box::new(var(0)),
            CBranch::new(var(result)),
            CBranch::new(next),
        );
        let write = Core::Let(
            LocalId(3),
            Class::Raw,
            Box::new(call(second, vec![var(2)])),
            Box::new(branch),
        );
        Core::Let(
            LocalId(2),
            Class::Raw,
            Box::new(call(first, vec![var(1)])),
            Box::new(write),
        )
    }

    #[test]
    fn checks_actual_code_and_entry_even_when_outputs_look_alike() {
        let original = function("original", trip("original", "read", "write", 1, 0));
        let defs = HashMap::new();
        let tables = Tables::new(&Program::from_functions(vec![]));
        let args = [Core::Int(0), Core::Int(1)];
        let check = |body, inputs: &[Core]| {
            let worker = function("worker", body);
            Relation {
                original: &original,
                worker: &worker,
                defs: &defs,
                tables: &tables,
                types: &[],
                fixed: &[],
                split: None,
            }
            .validates(&args, inputs)
        };
        let ok = trip("worker", "read", "write", 1, 0);
        assert!(check(ok.clone(), &args));
        assert!(!check(ok, &[Core::Int(1), Core::Int(0)]));
        assert!(!check(trip("worker", "write", "read", 1, 0), &args));
        assert!(!check(trip("worker", "read", "write", 0, 0), &args));
        assert!(!check(trip("worker", "read", "write", 1, 1), &args));
        assert!(!check(Core::Bubble, &args));
    }
}
