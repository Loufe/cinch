//! Evaluate a finite pull adapter tree against its consuming loop.
use super::*;

fn base(id: &GlobalId) -> &str {
    id.0.split('@').next().unwrap()
}

fn is_driver(id: &GlobalId) -> bool {
    matches!(base(id), "stream/fold.fold-pull" | "stream/fold.fold-steps")
}

fn state(e: &Core) -> Option<&[Core]> {
    let Core::App(h, args) = e else { return None };
    (matches!(&**h, Core::Ctor(id,_) if base(id)=="data/producer.TakeSt") && args.len() == 2)
        .then_some(args)
}

// This marker requests a representation choice during specialization.
// Constructor cancellation works on the logical value before that choice.
// Only discard the marker if the entire case disappears.
fn logical_scrutinee(e: &Core) -> &Core {
    if let Core::App(h, args) = e {
        if matches!(&**h, Core::Global(id, _) if id.0.starts_with("$poly_niche_scrut$"))
            && args.len() == 1
        {
            return &args[0];
        }
    }
    e
}

// Only eliminate a result allocation when it goes straight into a case
// or its outlined continuation. Never float a field past user effects.
fn scrutinized(v: LocalId, body: &Core) -> bool {
    match body {
        Core::Case { scrut, .. } => matches!(logical_scrutinee(scrut), Core::Var(x) if *x == v),
        Core::App(h, args) if matches!(&**h, Core::Global(id, _) if id.0.contains("$evk")) => {
            matches!(args.last(), Some(Core::Var(x)) if *x == v)
        }
        _ => false,
    }
}

struct Driver<'a, 'b> {
    defs: &'a HashMap<String, &'a FnDef>,
    tables: &'a Tables,
    fresh: &'a mut Fresh<'b>,
    target: GlobalId,
    source: GlobalId,
    split: bool,
    callbacks: HashSet<GlobalId>,
    fuel: usize,
}

impl Driver<'_, '_> {
    // Inspect every captured function before removing any evidence guard.
    // Unknown, open-row and resumable callbacks stay on the generic path.
    fn step(&mut self, e: &Core) -> Option<()> {
        self.fuel = self.fuel.checked_sub(1)?;
        let (h, args) = match e {
            Core::App(h, a) => (&**h, a.as_slice()),
            _ => (e, &[][..]),
        };
        let Core::Global(id, _) = h else { return None };
        let f = self.defs.get(id.0.as_str())?;

        if args.is_empty() {
            if !f.meta.no_evidence_yield || core_has_ev_or_bubble(&f.body) || f.params.is_empty() {
                return None;
            }
        } else {
            if !matches!(
                base(id),
                "stream/fold.map-step" | "stream/fold.filter-step" | "stream/fold.take-step"
            ) || args.len() + 1 != f.params.len()
            {
                return None;
            }
            for arg in args {
                self.step(arg)?;
            }
        }
        self.callbacks.insert(id.clone());
        Some(())
    }

    fn inline(&mut self, id: &GlobalId, classes: &[Class], args: &[Core]) -> Option<Core> {
        let f = *self.defs.get(id.0.as_str())?;

        if f.params.len() != args.len()
            || f.repr.params.len() != args.len()
            || f.ctor.is_some()
            || f.prim.is_some()
            || f.meta.prim_body
            || !f.meta.linear.is_empty()
            || f.hints.required_isa != 0
            || (f.hints.inline == Some(crate::core::InlineHint::Never)
                && !f.meta.ev_noinline
                && !id.0.contains("$evk"))
            || carries_quote(&f.body)
            || carries_count_ops(&f.body)
        {
            return None;
        }
        self.fuel = self.fuel.checked_sub(nodes(&f.body))?;
        let mut copy = f.body.clone();
        crate::core::subst_classes(&mut copy, classes);
        let mut names: HashMap<_, _> = (0..args.len())
            .map(|i| (LocalId(i), self.fresh.local()))
            .collect();
        rename_binders(&mut copy, &mut names, self.fresh);
        self.fresh.copied(id, &names);
        for (i, arg) in args.iter().enumerate().rev() {
            let v = names[&LocalId(i)];
            if matches!(arg, Core::Var(_) | Core::Unit | Core::Global(..))
                || state(arg)
                    .is_some_and(|fields| fields.iter().all(|field| matches!(field, Core::Var(_))))
                || matches!(arg,Core::App(h,saved) if matches!(&**h,Core::Global(g,_) if self.callbacks.contains(g) && self.defs[g.0.as_str()].params.len()>saved.len()))
            {
                subst(&mut copy, v, arg);
            } else {
                copy = Core::Let(
                    v,
                    f.repr.params[i].subst(classes),
                    Box::new(arg.clone()),
                    Box::new(copy),
                );
            }
        }
        self.go(copy)
    }

    // Push the waiting continuation through a decision. A computed scalar
    // stays bound once, including when a filter later drops its value.
    fn bind(&mut self, v: LocalId, c: Class, rhs: Core, mut body: Core) -> Option<Core> {
        self.fuel = self.fuel.checked_sub(1)?;
        match rhs {
            Core::Let(x, t, e, b) => Some(Core::Let(x, t, e, Box::new(self.bind(v, c, *b, body)?))),
            Core::If(test, mut y, mut n) => {
                *y.body = self.bind(v, c, (*y.body).clone(), body.clone())?;
                *n.body = self.bind(v, c, (*n.body).clone(), body)?;
                Some(Core::If(test, y, n))
            }
            Core::Var(_) => {
                subst(&mut body, v, &rhs);
                self.go(body)
            }
            Core::App(h, fields)
                if matches!(&*h,Core::Ctor(id,_) if base(id)=="data/producer.TakeSt")
                    && fields.len() == 2 =>
            {
                let Core::Ctor(_, classes) = &*h else {
                    return None;
                };
                let class = *classes.first()?;
                let x = self.fresh.local();
                let y = self.fresh.local();
                subst(
                    &mut body,
                    v,
                    &Core::App(h, vec![Core::Var(x), Core::Var(y)]),
                );
                let mut fields = fields.into_iter();
                let k = fields.next()?;
                let s = fields.next()?;
                self.go(Core::Let(
                    x,
                    Class::TObj,
                    Box::new(k),
                    Box::new(Core::Let(y, class, Box::new(s), Box::new(body))),
                ))
            }
            Core::App(ref h, _)
                if matches!(&**h, Core::Ctor(..))
                    && scrutinized(v, &body)
                    && uses_of(&body, v) == 1 =>
            {
                subst(&mut body, v, &rhs);
                self.go(body)
            }
            _ if matches!(&body,Core::Var(x) if *x==v) => Some(rhs),
            _ => {
                let mut tail = self.go(body)?;
                // More introduces a strict field binding for the next
                // accumulator. In first argument position the call already
                // enforces that order. Avoid charging the inliner for a
                // temporary absent from the direct recursive loop.
                if let Core::App(h, args) = &tail {
                    if matches!(&**h, Core::Global(id, _) if id == &self.target)
                        && matches!(args.first(), Some(Core::Var(x)) if *x == v)
                        && uses_of(&tail, v) == 1
                    {
                        subst(&mut tail, v, &rhs);
                        return Some(tail);
                    }
                }
                Some(Core::Let(v, c, Box::new(rhs), Box::new(tail)))
            }
        }
    }

    #[crate::grows_stack]
    fn go(&mut self, term: Core) -> Option<Core> {
        self.fuel = self.fuel.checked_sub(1)?;
        match term {
            Core::Let(v, c, rhs, body) => {
                let rest = if let Some(direct) = closed_loop::fallthrough(v, &body) {
                    let Core::App(head, _) = &*rhs else {
                        return None;
                    };
                    let mut callee = &**head;
                    while let Core::App(h, _) = callee {
                        callee = h;
                    }
                    if !matches!(callee, Core::Global(id, _) if id == &self.source || self.callbacks.contains(id))
                    {
                        return None;
                    }
                    direct.clone()
                } else {
                    *body
                };
                let value = self.go(*rhs)?;
                self.bind(v, c, value, rest)
            }
            Core::If(test, mut y, mut n) => {
                *y.body = self.go((*y.body).clone())?;
                *n.body = self.go((*n.body).clone())?;
                Some(Core::If(test, y, n))
            }
            Core::Case { scrut, alts } => {
                let mut dec = Core::Case {
                    scrut: Box::new(logical_scrutinee(&scrut).clone()),
                    alts,
                };
                if !known_constructor(&mut dec, &Scope::default(), self.tables)
                    && !known_constructor_computed(
                        &mut dec,
                        self.tables,
                        &HashMap::new(),
                        self.fresh,
                    )
                {
                    return None;
                }
                self.go(dec)
            }
            Core::App(mut h, mut args) => {
                while let Core::App(head, mut saved) = *h {
                    if !matches!(&*head,Core::Global(id,_) if self.callbacks.contains(id) && saved.len()<self.defs[id.0.as_str()].params.len())
                    {
                        return None;
                    }
                    saved.append(&mut args);
                    args = saved;
                    h = head;
                }
                if let Core::Global(id, ts) = &*h {
                    if id == &self.source {
                        let [Core::Unit, _, _, a, s] = args.as_slice() else {
                            return None;
                        };
                        let mut inputs = vec![a.clone()];
                        if self.split {
                            inputs.extend_from_slice(state(s)?)
                        } else {
                            inputs.push(s.clone())
                        }
                        return Some(Core::App(
                            Box::new(Core::Global(self.target.clone(), vec![])),
                            inputs,
                        ));
                    }
                    if self.callbacks.contains(id) || id.0.contains("$evk") {
                        return self.inline(id, ts, &args);
                    }
                }
                Some(Core::App(h, args))
            }
            _ => Some(term),
        }
    }
}

#[crate::grows_stack]
fn contains_driver(e: &Core) -> bool {
    if matches!(e, Core::Global(id, _) if is_driver(id)) {
        return true;
    }
    let mut found = false;
    visit_children(e, &mut |child| found = found || contains_driver(child));
    found
}

// Specialize all static arguments together. Dropping the callback and
// evidence parameters leaves exactly the accumulator and source state,
// with a separate counter when the initial state is a known TakeSt.
fn worker(
    node: &mut Core,
    defs: &HashMap<String, &FnDef>,
    tables: &Tables,
    fresh: &mut Fresh,
    index: usize,
) -> Option<FnDef> {
    let Core::App(h, args) = node else {
        return None;
    };
    let (Core::Global(id, ts), [Core::Unit, p @ Core::App(..), visit, z, s]) =
        (&**h, args.as_slice())
    else {
        return None;
    };
    if !is_driver(id) {
        return None;
    }
    let def = *defs.get(id.0.as_str())?;
    if def.params.len() != 5 || def.repr.params.len() != 5 || ts.iter().any(|c| c.is_param()) {
        return None;
    }
    let target = GlobalId(format!("{}.pipeline{}", id.0, index).into());
    fresh.unit = Some(target.clone());
    let mut d = Driver {
        defs,
        tables,
        fresh,
        source: id.clone(),
        target: target.clone(),
        split: state(s).is_some(),
        callbacks: HashSet::new(),
        fuel: 3000,
    };
    if nodes(p) > 32 || d.step(p).is_none() || d.step(visit).is_none() {
        return None;
    }
    let mut inputs = vec![z.clone()];
    let mut st = s.clone();
    let mut copy = def.clone();
    copy.id = target.clone();
    copy.repr.tparams = 0;
    copy.repr.result = copy.repr.result.map(|c| c.subst(ts));
    for c in &mut copy.repr.params {
        *c = c.subst(ts);
    }
    copy.repr.params.drain(..3);
    copy.params.drain(..3);
    copy.repr.dictionary_values.clear();
    copy.repr.value_params.clear();
    copy.meta.dicts.clear();
    copy.meta.unique_params.clear();
    copy.meta.immortal_params.clear();
    copy.meta.param_refinements.clear();
    if let Some(fields) = state(s) {
        inputs.extend_from_slice(fields);
        let Core::App(head, _) = st else {
            return None;
        };
        let Core::Ctor(_, classes) = &*head else {
            return None;
        };
        copy.repr.params[1] = Class::TObj;
        let Some(&class) = classes.first() else {
            return None;
        };
        copy.repr.params.push(class);
        copy.params.push("state".into());
        st = Core::App(head, vec![Core::Var(LocalId(1)), Core::Var(LocalId(2))]);
    } else {
        inputs.push(st);
        st = Core::Var(LocalId(1));
    }
    if let Some(projection) = d.fresh.projection.as_deref_mut() {
        projection.project_unit(
            id,
            &target,
            copy.params.len(),
            &HashMap::from([(LocalId(3), LocalId(0))]),
        );
    }
    let Some(mut out) = d.inline(
        id,
        ts,
        &[
            Core::Unit,
            p.clone(),
            visit.clone(),
            Core::Var(LocalId(0)),
            st,
        ],
    ) else {
        return None;
    };
    if carries_join(&out) || nodes(&out) > 384 || core_has_ev_or_bubble(&out) {
        return None;
    }
    let mut renames = HashMap::new();
    rename_binders(&mut out, &mut renames, fresh);
    fresh.copied_here(&renames);
    copy.body = out;
    copy.meta.contract.params.clear();
    copy.meta
        .contract
        .params
        .resize_with(copy.params.len(), Default::default);
    copy.meta.pure_arrows.clear();
    *node = Core::App(Box::new(Core::Global(target, vec![])), inputs);
    Some(copy)
}

// When the source includes the Step constructors, fuse before driving
// individual functions. Otherwise each callback gets a separate budget
// for unfolding library code, unlike one hand-written recursive function.
// With a precompiled base the constructor table becomes available only
// after representation specialization, so the simplifier retries there.
pub(crate) fn prepare(
    program: &mut Program,
    projection: Option<&mut crate::production_provenance::ProductionSourceProjection>,
) {
    if !program.fns.iter().any(|f| is_driver(&f.id))
        || !program
            .fns
            .iter()
            .any(|f| f.id.0.as_str() == "data/producer.Yield")
    {
        return;
    }
    let mut tables = Tables::new(program);
    let mut fresh = Fresh {
        local: max_local(program),
        join: max_join(program),
        projection,
        unit: None,
    };
    specialize(program, &mut tables, &mut fresh);
}

pub(super) fn specialize(program: &mut Program, tables: &mut Tables, fresh: &mut Fresh) {
    if !program.fns.iter().any(|f| is_driver(&f.id)) {
        return;
    }
    let defs: HashMap<_, _> = program
        .fns
        .iter()
        .map(|f| (f.id.0.to_string(), f))
        .collect();
    let mut changes = vec![];
    let mut workers = vec![];
    for (index, f) in program.fns.iter().enumerate() {
        if workers.len() >= SPEC_PER_CALLEE {
            break;
        }
        if f.repr.tparams != 0 || carries_quote(&f.body) || !contains_driver(&f.body) {
            continue;
        }
        let mut body = f.body.clone();
        let mut work = vec![&mut body];
        let before = workers.len();
        while let Some(node) = work.pop() {
            if workers.len() >= SPEC_PER_CALLEE {
                break;
            }
            if let Some(copy) = worker(node, &defs, tables, fresh, workers.len()) {
                workers.push(copy);
            }
            work.extend(child_slots(node));
        }
        if before != workers.len() {
            changes.push((index, body))
        }
    }
    fresh.unit = None;
    for (i, b) in changes {
        program.fns[i].body = b
    }
    for f in workers {
        tables.arity.insert(f.id.0.to_string(), f.params.len());
        tables
            .params
            .insert(f.id.0.to_string(), f.repr.params.clone());
        program.fns.push(f);
    }
}
