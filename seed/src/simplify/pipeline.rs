//! Evaluate a finite pull adapter tree against its consuming loop.
use super::*;

fn state(e: &Core) -> Option<(&GlobalId, &[Class], &[Core])> {
    let Core::App(h, fields) = e else { return None };
    let Core::Ctor(id, ts) = &**h else {
        return None;
    };
    (!fields.is_empty() && fields.len() <= 8 && !is_identity_bearing(&id.0))
        .then_some((id, ts, fields))
}
fn same_static(a: &Core, b: &Core) -> bool {
    match (a, b) {
        (Core::Unit, Core::Unit) => true,
        (Core::Global(x, t), Core::Global(y, u)) => x == y && t == u,
        (Core::App(f, x), Core::App(g, y)) => {
            same_static(f, g)
                && x.len() == y.len()
                && x.iter().zip(y).all(|(a, b)| same_static(a, b))
        }
        _ => false,
    }
}
fn nullary(e: &Core) -> bool {
    matches!(e, Core::Ctor(..))
        || matches!(e,Core::App(h,args) if args.is_empty() && matches!(&**h,Core::Ctor(..)))
}

fn literal(e: &Core) -> bool {
    matches!(e, Core::ConstBig { .. } | Core::Ctor(..))
        || matches!(e, Core::App(h, args) if matches!(&**h, Core::Ctor(..)) && args.is_empty())
}

fn inert(e: &Core) -> bool {
    matches!(e, Core::Var(_)) || literal(e)
}

// This marker requests a representation choice during specialization.
// Constructor cancellation works on the logical value before that choice.
// Only discard the marker if the entire case disappears.
pub(super) fn logical_scrutinee(e: &Core) -> &Core {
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
fn scrutinized(v: LocalId, body: &Core, defs: &HashMap<String, &FnDef>) -> bool {
    match body {
        Core::Case { scrut, .. } => matches!(logical_scrutinee(scrut), Core::Var(x) if *x == v),
        Core::App(h, args) if matches!(&**h, Core::Global(id, _) if defs.get(id.0.as_str()).is_some_and(|f| f.meta.ev_continuation)) =>
        {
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
    split: Option<(GlobalId, Vec<Class>, Vec<Class>)>,
    fixed: Vec<Core>,
    types: Vec<Class>,
    edges: usize,
    unrolling: bool,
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
            if args.len() >= f.params.len() {
                return None;
            }
            for arg in args {
                self.step(arg)?;
            }
        }
        self.callbacks.insert(id.clone());
        Some(())
    }

    // A strict constructor factory must forward each argument exactly once in order.
    fn initial(&self, input: &Core) -> Option<Core> {
        let Core::App(h, args) = input else {
            return None;
        };
        let Core::Global(id, ts) = &**h else {
            return None;
        };
        let f = self.defs.get(id.0.as_str())?;
        if f.params.len() != args.len()
            || f.prim.is_some()
            || f.meta.prim_body
            || !f.meta.linear.is_empty()
            || f.hints.required_isa != 0
            || f.hints.inline == Some(crate::core::InlineHint::Never)
        {
            return None;
        }
        state(&f.body)?;
        let mut result = f.body.clone();
        crate::core::subst_classes(&mut result, ts);
        let Core::App(_, fields) = &mut result else {
            return None;
        };
        let mut i = 0;
        for field in fields {
            if matches!(field,Core::Var(v) if v.0==i) {
                *field = args.get(i)?.clone();
                i += 1;
            } else if !literal(field) {
                return None;
            }
        }
        (i == args.len()).then_some(result)
    }
    fn split_fields(&self, e: &Core) -> Option<&[Class]> {
        let (id, ts, fields) = state(e)?;
        let (key, types, layout) = self.split.as_ref()?;
        (id == key && ts == types && fields.len() == layout.len()).then_some(layout)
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
                && !f.meta.ev_continuation)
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
                || nullary(arg)
                || (self.split_fields(arg).is_some() && state(arg)?.2.iter().all(inert))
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
            _ if nullary(&rhs)
                || (self.split_fields(&rhs).is_some() && state(&rhs)?.2.iter().all(inert)) =>
            {
                subst(&mut body, v, &rhs);
                self.go(body)
            }
            _ if self.split_fields(&rhs).is_some() => {
                let layout = self.split_fields(&rhs)?.to_vec();
                let Core::App(h, fields) = rhs else {
                    return None;
                };
                let vars: Vec<_> = fields.iter().map(|_| self.fresh.local()).collect();
                subst(
                    &mut body,
                    v,
                    &Core::App(h, vars.iter().copied().map(Core::Var).collect()),
                );
                for ((var, class), field) in vars.into_iter().zip(layout).zip(fields).rev() {
                    body = Core::Let(var, class, Box::new(field), Box::new(body));
                }
                self.go(body)
            }
            Core::App(ref h, _)
                if matches!(&**h, Core::Ctor(..))
                    && scrutinized(v, &body, self.defs)
                    && uses_of(&body, v) == 1 =>
            {
                subst(&mut body, v, &rhs);
                self.go(body)
            }
            _ if matches!(&body,Core::Var(x) if *x==v) => Some(rhs),
            _ => {
                let mut tail = self.go(body)?;
                // A constructor can introduce a strict binding for the next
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

    // A strict product may sequence several effectful field initializers.
    // Follow only guarded direct continuation edges ending in construction.
    // This is a candidate filter. Relation::validates independently follows
    // the actual arguments and requires every guarded call to be non-yielding.
    fn constructs_result(&self, body: &Core, remaining: usize) -> bool {
        match body {
            Core::App(h, _) => matches!(&**h, Core::Ctor(..)),
            Core::Let(v, _, _, rest) if remaining > 0 => {
                let Some(Core::App(h, _)) = closed_loop::fallthrough(*v, rest) else {
                    return false;
                };
                let Core::Global(id, _) = &**h else {
                    return false;
                };
                self.defs.get(id.0.as_str()).is_some_and(|cont| {
                    cont.meta.ev_continuation && self.constructs_result(&cont.body, remaining - 1)
                })
            }
            _ => false,
        }
    }

    // lower_ev sequences potentially suspending constructor fields before
    // building the constructor. An outer guard around that sequence is
    // redundant if the inner call is closed and the outlined continuation
    // only constructs the result. A tail call there could suspend again.
    fn guarded_call(&self, rhs: &Core) -> bool {
        let mut callee = rhs;
        if let Core::Let(v, _, value, body) = rhs {
            let Some(Core::App(h, _)) = closed_loop::fallthrough(*v, body) else {
                return false;
            };
            let Core::Global(id, _) = &**h else {
                return false;
            };
            let Some(cont) = self.defs.get(id.0.as_str()) else {
                return false;
            };
            if !cont.meta.ev_continuation || !self.constructs_result(&cont.body, 16) {
                return false;
            }
            callee = value;
        }
        while let Core::App(h, _) = callee {
            callee = h;
        }
        matches!(callee, Core::Global(id, _) if id == &self.source || self.callbacks.contains(id))
    }

    #[crate::grows_stack]
    fn go(&mut self, term: Core) -> Option<Core> {
        self.fuel = self.fuel.checked_sub(1)?;
        match term {
            Core::Let(v, c, rhs, body) => {
                // Lowering can guard the result of a whole computation,
                // including another guarded callback. Normalize inside out.
                // A compound RHS needs its own non-suspension proof.
                let direct = closed_loop::fallthrough(v, &body);
                if direct.is_some() && !self.guarded_call(&rhs) {
                    return None;
                }
                let value = self.go(*rhs)?;
                let rest = if let Some(direct) = direct {
                    direct.clone()
                } else {
                    *body
                };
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
                        if self.unrolling
                            || ts != &self.types
                            || args.len() != self.defs[id.0.as_str()].params.len()
                            || !self.fixed.iter().zip(&args).all(|(x, y)| same_static(x, y))
                        {
                            return None;
                        }
                        let mut inputs = args[self.fixed.len()..].to_vec();
                        if self.split.is_some() {
                            let last = inputs.pop()?;
                            if nullary(&last) {
                                self.unrolling = true;
                                let result = self.inline(id, ts, &args);
                                self.unrolling = false;
                                return result;
                            }
                            self.split_fields(&last)?;
                            inputs.extend_from_slice(state(&last)?.2);
                        }
                        self.edges += 1;
                        return Some(Core::App(
                            Box::new(Core::Global(self.target.clone(), vec![])),
                            inputs,
                        ));
                    }
                    if self.callbacks.contains(id)
                        || self
                            .defs
                            .get(id.0.as_str())
                            .is_some_and(|f| f.meta.ev_continuation)
                    {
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
fn mentions(e: &Core, id: &GlobalId) -> bool {
    let mut found = matches!(e,Core::Global(g,_) if g==id);
    visit_children(e, &mut |child| found = found || mentions(child, id));
    found
}

// A partial application in the static prefix is what the ordinary
// single-argument specializer cannot see through in one pass.
fn candidate(e: &Core) -> bool {
    let Core::App(h, args) = e else { return false };
    matches!(&**h, Core::Global(..))
        && args
            .iter()
            .skip_while(|a| matches!(a, Core::Unit | Core::Global(..)))
            .next()
            .is_some_and(|a| matches!(a, Core::App(head, _) if matches!(&**head, Core::Global(..))))
}

#[crate::grows_stack]
fn has_static_call(e: &Core) -> bool {
    if candidate(e) {
        return true;
    }
    let mut found = false;
    visit_children(e, &mut |child| found = found || has_static_call(child));
    found
}

// Evaluate only the value-producing fragment: closed data, partial
// applications, and projections of known constructors. A saturated call
// must itself reduce in that fragment. In particular a strict field that
// reads, throws, diverges, or needs a dictionary prevents elimination.
struct StaticValues<'a> {
    defs: &'a HashMap<String, &'a FnDef>,
    fuel: usize,
}

impl StaticValues<'_> {
    fn fields<'a>(
        &self,
        value: &Core,
        v: LocalId,
        body: &'a Core,
    ) -> Option<(&'a Core, Vec<(LocalId, Core)>)> {
        let Core::Case { scrut, alts } = body else {
            return None;
        };
        if !matches!(logical_scrutinee(scrut), Core::Var(x) if *x == v) {
            return None;
        }
        let (id, _, args) = state(value)?;
        let (tag, arity) = self.defs.get(id.0.as_str())?.ctor?;
        let [alt] = alts.as_slice() else { return None };
        let CPat::Con {
            tag: pat, fields, ..
        } = &alt.pat
        else {
            return None;
        };
        if tag != *pat || fields.len() != arity || args.len() != arity || alt.weight.is_some() {
            return None;
        }
        Some((
            &alt.body,
            fields.iter().copied().zip(args.iter().cloned()).collect(),
        ))
    }

    #[crate::grows_stack]
    fn eval(&mut self, e: &Core, env: &HashMap<LocalId, Core>) -> Option<Core> {
        self.fuel = self.fuel.checked_sub(1)?;
        match e {
            Core::Var(v) => env.get(v).cloned(),
            Core::Int(_) | Core::ConstBig { .. } | Core::Unit | Core::Bool(_) => Some(e.clone()),
            Core::Global(id, _) if !self.defs.get(id.0.as_str())?.params.is_empty() => {
                Some(e.clone())
            }
            Core::Let(v, _, rhs, body) => {
                let value = self.eval(rhs, env)?;
                let (tail, bindings) = self.fields(&value, *v, body)?;
                let mut scope = env.clone();
                scope.insert(*v, value);
                scope.extend(bindings);
                self.eval(tail, &scope)
            }
            Core::App(h, args) => {
                if args.len() > 16 {
                    return None;
                }
                let values = args
                    .iter()
                    .map(|x| self.eval(x, env))
                    .collect::<Option<Vec<_>>>()?;
                match &**h {
                    Core::Ctor(id, _)
                        if state(e).is_some()
                            && self.defs.get(id.0.as_str())?.ctor?.1 == args.len() =>
                    {
                        Some(Core::App(h.clone(), values))
                    }
                    Core::Global(id, ts) => {
                        let f = *self.defs.get(id.0.as_str())?;
                        if !f.meta.linear.is_empty() || f.hints.required_isa != 0 {
                            return None;
                        }
                        if args.len() < f.params.len() {
                            return Some(Core::App(h.clone(), values));
                        }
                        if args.len() != f.params.len()
                            || !f.meta.pure
                            || f.prim.is_some()
                            || f.meta.prim_body
                            || f.ctor.is_some()
                            || f.hints.inline == Some(crate::core::InlineHint::Never)
                            || nodes(&f.body) > 96
                            || ts.iter().any(|c| c.is_param())
                        {
                            return None;
                        }
                        let mut body = f.body.clone();
                        crate::core::subst_classes(&mut body, ts);
                        let scope = values
                            .into_iter()
                            .enumerate()
                            .map(|(i, x)| (LocalId(i), x))
                            .collect();
                        self.eval(&body, &scope)
                    }
                    _ => None,
                }
            }
            _ => None,
        }
        .filter(|term| nodes(term) <= 64)
    }

    fn expose(&mut self, e: &Core) -> Option<Core> {
        let Core::Let(v, _, rhs, body) = e else {
            return None;
        };
        if !matches!(&**body, Core::Case { .. })
            || !matches!(&**rhs, Core::App(h, _) if matches!(&**h, Core::Global(..)))
        {
            return None;
        }
        let value = self.eval(rhs, &HashMap::new())?;
        let (tail, bindings) = self.fields(&value, *v, body)?;
        if uses_of(tail, *v) != 0 || nodes(tail) > 128 {
            return None;
        }
        let mut call = tail.clone();
        for (field, arg) in bindings {
            if uses_of(tail, field) > 1 {
                return None;
            }
            subst(&mut call, field, &arg);
        }
        Some(call)
    }
}

// Specialize all static arguments together. Dropping the callback and
// evidence parameters leaves exactly the accumulator and source state,
// with each field of a known state constructor in a separate parameter.
fn worker(
    node: &mut Core,
    defs: &HashMap<String, &FnDef>,
    tables: &Tables,
    fresh: &mut Fresh,
    index: usize,
) -> Option<FnDef> {
    if !candidate(node) {
        let mut exposed = StaticValues { defs, fuel: 128 }.expose(node)?;
        // Preserve the strict context (e.g. comparing a fold's result).
        // Commit the projection only after a worker validates in place.
        let mut pending = vec![&mut exposed];
        while let Some(inner) = pending.pop() {
            if candidate(inner) {
                if let Some(copy) = worker(inner, defs, tables, fresh, index) {
                    *node = exposed;
                    return Some(copy);
                }
            }
            if matches!(inner, Core::App(..) | Core::Let(..)) {
                pending.extend(child_slots(inner));
            }
        }
        return None;
    }
    let Core::App(h, args) = node else {
        return None;
    };
    let Core::Global(id, ts) = &**h else {
        return None;
    };
    let def = *defs.get(id.0.as_str())?;
    if def.params.len() != args.len()
        || def.repr.params.len() != args.len()
        || ts.iter().any(|c| c.is_param())
        || args.len() < 2
    {
        return None;
    }
    let target = GlobalId(format!("{}.pipeline{}", id.0, index).into());
    if defs.contains_key(target.0.as_str()) {
        return None;
    }
    fresh.unit = Some(target.clone());
    let mut d = Driver {
        defs,
        tables,
        fresh,
        source: id.clone(),
        target: target.clone(),
        split: None,
        fixed: vec![],
        types: ts.clone(),
        edges: 0,
        unrolling: false,
        callbacks: HashSet::new(),
        fuel: 3000,
    };
    let mut k = args.iter().take_while(|a| matches!(a, Core::Unit)).count();
    let mut partial = false;
    for a in &args[k..] {
        if k + 1 == args.len() {
            break;
        }
        match a {
            Core::Global(..) => {}
            Core::App(h, saved) if matches!(&**h,Core::Global(g,_) if defs.get(g.0.as_str()).is_some_and(|f| f.params.len()>saved.len())) =>
            {
                partial = true;
            }
            _ => break,
        }
        if nodes(a) > 32 {
            return None;
        }
        d.step(a)?;
        k += 1;
    }
    // A recursive edge can be in an outlined continuation. Only the
    // normalized body can establish that we actually redirected one.
    if !partial {
        return None;
    }
    d.fixed = args[..k].to_vec();
    let mut inputs = args[k..].to_vec();
    let mut actuals = d.fixed.clone();
    actuals.extend((0..inputs.len()).map(|i| Core::Var(LocalId(i))));
    let mut copy = def.clone();
    copy.id = target.clone();
    copy.repr.tparams = 0;
    copy.repr.result = copy.repr.result.map(|c| c.subst(ts));
    for c in &mut copy.repr.params {
        *c = c.subst(ts);
    }
    copy.repr.params.drain(..k);
    copy.params.drain(..k);
    copy.repr.dictionary_values.clear();
    copy.repr.value_params.clear();
    copy.meta.dicts.clear();
    copy.meta.unique_params.clear();
    copy.meta.immortal_params.clear();
    copy.meta.param_refinements.clear();
    let last = inputs.last()?;
    let st = d.initial(last).unwrap_or_else(|| last.clone());
    if let Some((ctor, classes, fields)) = state(&st) {
        let ctor_def = defs.get(ctor.0.as_str())?;
        let layout: Vec<_> = ctor_def
            .repr
            .fields
            .iter()
            .map(|c| c.subst(classes))
            .collect();
        if layout.len() != fields.len() || layout.iter().any(|c| c.is_param()) {
            return None;
        }
        inputs.pop();
        actuals.pop();
        copy.params.pop();
        copy.repr.params.pop();
        let start = inputs.len();
        inputs.extend_from_slice(fields);
        copy.repr.params.extend_from_slice(&layout);
        copy.params
            .extend((0..fields.len()).map(|i| format!("field{i}").into()));
        actuals.push(Core::App(
            Box::new(Core::Ctor(ctor.clone(), classes.to_vec())),
            (start..inputs.len())
                .map(|i| Core::Var(LocalId(i)))
                .collect(),
        ));
        d.split = Some((ctor.clone(), classes.to_vec(), layout));
    }
    if let Some(projection) = d.fresh.projection.as_deref_mut() {
        let map = (0..args.len() - k - usize::from(d.split.is_some()))
            .map(|i| (LocalId(i + k), LocalId(i)))
            .collect();
        projection.project_unit(id, &target, copy.params.len(), &map);
    }
    let mut out = d.inline(id, ts, &actuals)?;
    if d.edges == 0 || mentions(&out, id) {
        return None;
    }
    if carries_join(&out) || nodes(&out) > 384 || core_has_ev_or_bubble(&out) {
        return None;
    }
    let fixed = d.fixed;
    let split = d.split;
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
    let relation = simulation::Relation {
        defs,
        tables,
        original: def,
        types: ts,
        worker: &copy,
        fixed: &fixed,
        split: split.as_ref(),
    };
    if !relation.validates(args, &inputs) {
        return None;
    }
    *node = Core::App(Box::new(Core::Global(target, vec![])), inputs);
    Some(copy)
}

// Fuse before per-function inlining budgets diverge. Retry once foreign
// constructor metadata is available after representation specialization.
pub(crate) fn prepare(
    program: &mut Program,
    projection: Option<&mut crate::production_provenance::ProductionSourceProjection>,
) {
    if !program
        .fns
        .iter()
        .any(|f| f.repr.tparams == 0 && has_static_call(&f.body))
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
    specialize(program, &[], &mut tables, &mut fresh);
}

pub(super) fn specialize(
    program: &mut Program,
    foreign: &[FnDef],
    tables: &mut Tables,
    fresh: &mut Fresh,
) {
    let defs: HashMap<_, _> = foreign
        .iter()
        .filter(|f| f.ctor.is_some())
        .chain(program.fns.iter())
        .map(|f| (f.id.0.to_string(), f))
        .collect();
    let mut changes = vec![];
    let mut workers = vec![];
    for (index, f) in program.fns.iter().enumerate() {
        if workers.len() >= SPEC_PER_CALLEE {
            break;
        }
        if f.repr.tparams != 0 || carries_quote(&f.body) || !has_static_call(&f.body) {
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
