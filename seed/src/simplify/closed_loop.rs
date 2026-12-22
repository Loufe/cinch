//! Specialization of callbacks in evidence-lowered workers.
use super::*;
use crate::core::CBranch;

// carries_join also rejects Bubble. Here we can model a return sentinel
// explicitly, but still must not move jumps across their lexical target.
#[crate::grows_stack]
fn has_jump(e: &Core) -> bool {
    matches!(e, Core::Join { .. } | Core::Jump { .. })
        || child_slots_imm(e).into_iter().any(has_jump)
}

struct Callback {
    guarded: bool,
    isa: u64,
    arity: usize,
    body: Core,
}

/// A callback whose two results feed a decision is profitable even when
/// the general inliner declines to duplicate its conditional. Commit a
/// copy only when the consumer and both returned constructors disappear.
pub(super) fn consume_callbacks(
    program: &mut Program,
    specs: &SpecState,
    tables: &Tables,
    fresh: &mut Fresh,
    ticks: &mut Ticks,
) {
    if specs.workers.is_empty() {
        return;
    }
    let callbacks: HashMap<_, _> = program
        .fns
        .iter()
        .filter(|f| {
            specs.callbacks.contains(&f.id.symbol())
                && f.prim.is_none()
                && f.ctor.is_none()
                && !f.meta.prim_body
                && (f.meta.ev_noinline || f.hints.inline != Some(crate::core::InlineHint::Never))
                && matches!(f.body, Core::Let(..) | Core::If(..))
                && nodes(&f.body) <= 128
                && !carries_quote(&f.body)
                && !carries_count_ops(&f.body)
                && if f.meta.ev_noinline {
                    !has_jump(&f.body)
                } else {
                    !carries_join(&f.body)
                }
        })
        .map(|f| {
            (
                f.id.symbol(),
                Callback {
                    guarded: f.meta.ev_noinline,
                    isa: f.hints.required_isa,
                    arity: f.params.len(),
                    body: f.body.clone(),
                },
            )
        })
        .collect();
    if callbacks.is_empty() {
        return;
    }
    for f in &mut program.fns {
        if !specs.workers.contains(&f.id.symbol()) {
            continue;
        }
        let classes = unit_classes(f);
        fresh.unit = Some(f.id.clone());
        let mut work = vec![&mut f.body];
        let mut budget = 4;
        while let Some(node) = work.pop() {
            if budget == 0 {
                break;
            }
            if let Some(result) = fuse(
                node,
                &callbacks,
                f.hints.required_isa,
                tables,
                &classes,
                fresh,
            ) {
                *node = result;
                ticks.fire(Rule::CaseOfCase);
                budget -= 1;
            }
            work.extend(child_slots(node));
        }
    }
}

fn local_arguments(args: &[Core]) -> Option<HashMap<LocalId, LocalId>> {
    args.iter()
        .enumerate()
        .map(|(i, a)| match a {
            Core::Var(v) => Some((LocalId(i), *v)),
            _ => None,
        })
        .collect()
}

#[crate::grows_stack]
fn safe_to_copy(e: &Core) -> bool {
    !matches!(e, Core::Bubble | Core::EvAllocEntry)
        && child_slots_imm(e).into_iter().all(safe_to_copy)
}

// A callback's Bubble returns zero to its caller. Inside a copied branch
// it must produce that sentinel locally so the original guard can install
// the continuation. Reject nested returns and stack-allocated handlers.
#[crate::grows_stack]
fn localize_returns(term: &mut Core, class: Class) -> bool {
    match term {
        Core::Bubble => {
            *term = Core::Zero(class);
            true
        }
        Core::Let(_, _, value, body) => safe_to_copy(value) && localize_returns(body, class),
        Core::If(test, yes, no) => {
            safe_to_copy(test)
                && localize_returns(&mut yes.body, class)
                && localize_returns(&mut no.body, class)
        }
        _ => safe_to_copy(term),
    }
}

// If a field or test calls an opaque function, keep the status read.
// Evaluate fields at their original strict position and sink only the
// unobserved constructor past the check. The success case consumes it
// immediately. No capture or abort path may read the packet.
fn guarded_case(
    result: LocalId,
    packet: &Core,
    rest: &Core,
    tables: &Tables,
    fresh: &mut Fresh,
) -> Option<Core> {
    let (h, args): (&Core, &[Core]) = match packet {
        Core::App(h, args) => (h, args),
        Core::Ctor(..) => (packet, &[]),
        _ => return None,
    };
    let Core::Ctor(name, _) = h else {
        return None;
    };
    if is_identity_bearing(&name.symbol()) || uses_of(rest, result) != 1 {
        return None;
    }
    let (tag, _) = tables.ctors.get(name.as_str())?;
    let mut out = rest.clone();
    let Core::Let(_, _, _, branch) = &mut out else {
        return None;
    };
    let Core::If(_, normal, _) = branch.as_mut() else {
        return None;
    };
    let Core::Case { scrut, alts } = normal.body.as_mut() else {
        return None;
    };
    let classes = alts.iter().find_map(|arm| match &arm.pat {
        CPat::Con {
            tag: t, classes, ..
        } if t == tag => Some(classes),
        _ => None,
    })?;
    if classes.len() != args.len() || !matches!(scrut.as_ref(), Core::Var(v) if *v == result) {
        return None;
    }
    let fields: Vec<_> = classes
        .iter()
        .map(|c| (fresh.local(), concrete(*c)))
        .collect();
    **scrut = Core::App(
        Box::new(h.clone()),
        fields.iter().map(|(v, _)| Core::Var(*v)).collect(),
    );
    if !known_constructor(&mut normal.body, &Scope::default(), tables) {
        return None;
    }
    for ((id, class), arg) in fields.into_iter().zip(args).rev() {
        out = Core::Let(id, class, Box::new(arg.clone()), Box::new(out));
    }
    Some(out)
}

fn fuse(
    term: &Core,
    callbacks: &HashMap<crate::core::InternedStr, Callback>,
    isa: u64,
    tables: &Tables,
    classes: &HashMap<LocalId, Class>,
    fresh: &mut Fresh,
) -> Option<Core> {
    let Core::Let(id, class, rhs, rest) = term else {
        return None;
    };
    let Core::App(head, args) = rhs.as_ref() else {
        return None;
    };
    let Core::Global(name, _) = head.as_ref() else {
        return None;
    };
    let cb = callbacks.get(&name.symbol())?;
    if args.len() != cb.arity || isa & cb.isa != cb.isa {
        return None;
    }
    // Distribute a guarded binding over a callback's conditional.
    // The test executes once. A branch that constructs a result without
    // yielding can enter the normal continuation directly. The other
    // branch retains its original status check, capture and abort arms.
    if let Some(success) = fallthrough(*id, rest) {
        if !matches!(success, Core::Case { scrut, .. } if matches!(scrut.as_ref(), Core::Var(v) if v == id))
            || carries_quote(rest)
            || carries_count_ops(rest)
            || has_jump(rest)
            || nodes(rest) > 160
        {
            return None;
        }
        let mut names = local_arguments(args)?;
        let mut copy = cb.body.clone();
        rename_binders(&mut copy, &mut names, fresh);
        let Core::If(test, yes, no) = &mut copy else {
            return None;
        };
        let empty = HashSet::new();
        let mut primitives = HashSet::new();
        if let Core::App(h, _) = test.as_ref() {
            if let Core::Global(g, _) = h.as_ref() {
                if matches!(prim_machine_global_op(&g.symbol()), Some(PrimOp::Cmp { .. })) {
                    primitives.insert(g.to_string());
                }
            }
        }
        if carries_join(test) || !safe_to_copy(test) {
            return None;
        }
        if !matches!(class, Class::Obj | Class::TObj) {
            return None;
        }
        let direct = |arm: &Core| {
            (matches!(arm, Core::App(h, _) if matches!(h.as_ref(), Core::Ctor(..)))
                || matches!(arm, Core::Ctor(..)))
                && !carries_join(arm)
                && safe_to_copy(arm)
        };
        let (fast, slow) = match (direct(&yes.body), direct(&no.body)) {
            (true, _) => (yes, no),
            (false, true) => (no, yes),
            _ => return None,
        };
        let test_yields = expr_may_yield(test, &empty, &primitives);
        let mut consume = |arm: &Core| {
            if !test_yields && !expr_may_yield(arm, &empty, &empty) {
                Some(Core::Let(
                    *id,
                    *class,
                    Box::new(arm.clone()),
                    Box::new(success.clone()),
                ))
            } else {
                guarded_case(*id, arm, rest, tables, fresh)
            }
        };
        let mut fused = consume(&fast.body)?;
        slow.body = if direct(&slow.body) {
            Box::new(consume(&slow.body)?)
        } else {
            if !localize_returns(&mut slow.body, *class) {
                return None;
            }
            Box::new(Core::Let(*id, *class, slow.body.clone(), rest.clone()))
        };
        let mut locals = HashMap::new();
        rename_binders(&mut fused, &mut locals, fresh);
        fresh.copied_here(&locals);
        fast.body = Box::new(fused);
        names.retain(|local, _| local.0 >= cb.arity);
        fresh.copied(name, &names);
        return Some(copy);
    }
    if cb.guarded {
        return None;
    }
    let Core::Case { scrut, alts } = rest.as_ref() else {
        return None;
    };
    if !matches!(scrut.as_ref(), Core::Var(v) if v == id)
        || alts
            .iter()
            .any(|a| a.weight.is_some() || !matches!(a.pat, CPat::Con { .. }))
        || uses_of(rest, *id) != 1
        || carries_quote(rest)
        || carries_count_ops(rest)
    {
        return None;
    }
    let mut renames = local_arguments(args)?;
    let mut copy = cb.body.clone();
    rename_binders(&mut copy, &mut renames, fresh);
    // Keep strict work before the decision (for example reading the
    // next item) in place, exactly once, including on the Done path.
    let mut result = &mut copy;
    while let Core::Let(_, _, _, body) = result {
        result = body;
    }
    let Core::If(_, yes, no) = result else {
        return None;
    };
    // Distinct tags select distinct arms, so neither work nor binder IDs
    // are duplicated. Keep strict field evaluation inside its branch.
    let mut reduce = |arm: &Core| {
        let mut tail = arm;
        let mut prefix = vec![];
        while let Core::Let(local, class, value, body) = tail {
            prefix.push((*local, *class, value));
            tail = body;
        }
        let ctor = match tail {
            Core::App(h, _) => h.as_ref(),
            _ => tail,
        };
        let Core::Ctor(name, _) = ctor else {
            return None;
        };
        let &(tag, _) = tables.ctors.get(name.as_str())?;
        let mut decision = Core::Case {
            scrut: Box::new(tail.clone()),
            alts: alts.clone(),
        };
        if !known_constructor(&mut decision, &Scope::default(), tables)
            && !known_constructor_computed(&mut decision, tables, classes, fresh)
        {
            return None;
        }
        for (local, class, value) in prefix.into_iter().rev() {
            decision = Core::Let(local, class, value.clone(), Box::new(decision));
        }
        Some((tag, decision))
    };

    let (a, first) = reduce(&yes.body)?;
    let (b, second) = reduce(&no.body)?;
    if a == b {
        return None;
    }
    *yes.body = first;
    *no.body = second;
    renames.retain(|local, _| local.0 >= cb.arity);
    fresh.copied(name, &renames);
    Some(copy)
}

/// Evidence lowering outlines the rest of a potentially suspending call.
/// Restore its direct (non-suspending) arm before tying recursive calls
/// to the specialized worker. The capture arm still uses the original
/// continuation and preserves its full environment.
#[crate::grows_stack]
pub(super) fn rejoin_continuations(
    term: &mut Core,
    candidates: &HashMap<String, &FnDef>,
    fresh: &mut Fresh,
    copies: &mut Vec<(GlobalId, HashMap<LocalId, LocalId>)>,
    budget: &mut usize,
) {
    if let Core::App(head, args) = term {
        if let Core::Global(id, _) = head.as_ref() {
            if let Some(def) = candidates
                .get(id.as_str())
                .filter(|f| f.meta.ev_continuation)
            {
                let size = nodes(&def.body);
                if size > *budget || args.len() != def.params.len() {
                    return;
                }
                let Some(mut names) = local_arguments(args) else {
                    return;
                };
                let mut body = def.body.clone();
                rename_binders(&mut body, &mut names, fresh);
                if fresh.projection.is_some() {
                    names.retain(|local, _| local.0 >= args.len());
                    copies.push((id.clone(), names));
                }
                *budget -= size;
                // An effectful source followed by an effectful consumer
                // has nested continuations. Charge both to the same budget.
                rejoin_continuations(&mut body, candidates, fresh, copies, budget);
                *term = body;
                return;
            }
        }
    }
    for child in child_slots(term) {
        rejoin_continuations(child, candidates, fresh, copies, budget);
    }
}

/// Match lower_ev's status comparison and bubble arm. Do not remove
/// checks used by handler dispatch or resumptions.
pub(super) fn fallthrough(result: LocalId, body: &Core) -> Option<&Core> {
    let Core::Let(status, Class::Raw, read, check) = body else {
        return None;
    };
    if !is_ev_is_yielding_call(read) {
        return None;
    }
    let Core::If(test, yes, no) = check.as_ref() else {
        return None;
    };
    let Core::App(cmp, operands) = test.as_ref() else {
        return None;
    };
    if !matches!(operands.as_slice(), [Core::Var(v), Core::Int(0)] if v == status) {
        return None;
    }
    let Core::Prim(PrimOp::Cmp {
        ty: Scalar::I64,
        op,
    }) = cmp.as_ref()
    else {
        return None;
    };
    // Tracing only observes an abort. A proven non-yielding call never
    // reaches the site. Keep the original arm on every suspending path.
    let bubble = |mut e: &Core| {
        while let Core::Let(_, Class::Raw, site, rest) = e {
            if !matches!(site.as_ref(), Core::App(h, _) if matches!(h.as_ref(),
                Core::Prim(PrimOp::Ev { op: crate::core::EvOp::TraceSite, .. }))) {
                return false;
            }
            e = rest;
        }
        matches!(e, Core::Bubble | Core::Zero(_))
    };
    match op {
        CmpOp::Ne
            if bubble(&yes.body) && matches!(no.body.as_ref(), Core::Var(v) if *v == result) =>
        {
            Some(&no.body)
        }
        CmpOp::Eq if !mentions(&yes.body, *status) => {
            let Core::If(_, abort, _) = no.body.as_ref() else {
                return None;
            };
            bubble(&abort.body).then_some(&yes.body)
        }
        _ => None,
    }
}

// Let G(v) = if yielding then Bubble else v. The read has no effects
// and Bubble returns the zero sentinel, so G(G(v)) = G(v). For each
// tail edge G(f(args)) introduce a worker with invariant w = G . f.
// In w's body push G through the result positions only. The same edge
// becomes G(G(f(args))) = w(args), with no test on the back edge.
// Keep the original entry since an unguarded call need not equal G . f.
pub(super) fn guard_tails(program: &mut Program, fresh: &mut Fresh) {
    let mut copies = vec![];
    let mut symbols: HashSet<_> = program.fns.iter().map(|f| f.id).collect();
    for f in &mut program.fns {
        // At most one bounded worker per definition. A global clone count
        // would make stack safety depend on unrelated definitions and order.
        if !f.meta.ev_noinline
            || f.repr.tparams != 0
            || !f.meta.linear.is_empty()
            || !matches!(f.repr.result, Some(Class::TObj | Class::Obj | Class::Raw))
            || carries_quote(&f.body)
            || has_jump(&f.body)
            || carries_count_ops(&f.body)
            || nodes(&f.body) > 512
        {
            continue;
        }
        let target = GlobalId::new(format!("{}#guarded", f.id.symbol()));
        if !symbols.insert(target) {
            continue;
        }
        let mut worker = f.clone();
        let mut changed = false;
        rewrite_returns(&mut worker.body, &mut |term| {
            if let Some(call) = guarded_edge(term, f, target) {
                *term = call;
                changed = true;
            }
        });
        if !changed {
            continue;
        }
        f.body = worker.body.clone();
        worker.id = target;
        rewrite_returns(&mut worker.body, &mut |term| {
            if matches!(term, Core::Let(..) | Core::If(..) | Core::Case { .. }) {
                return;
            }
            if matches!(term, Core::App(h, _) if matches!(h.as_ref(), Core::Global(id, _) if *id == target))
                || matches!(term, Core::Bubble | Core::Zero(_) | Core::Fault)
            {
                return;
            }
            let v = fresh.local();
            let status = fresh.local();
            let read = Core::App(
                Box::new(Core::Prim(PrimOp::Ev {
                    op: crate::core::EvOp::IsYielding,
                    class: Class::Raw,
                })),
                vec![Core::Int(0)],
            );
            let test = Core::App(
                Box::new(Core::Prim(PrimOp::Cmp {
                    ty: Scalar::I64,
                    op: CmpOp::Ne,
                })),
                vec![Core::Var(status), Core::Int(0)],
            );
            let result = Core::If(
                Box::new(test),
                CBranch::new(Core::Bubble),
                CBranch::new(Core::Var(v)),
            );
            let guard = Core::Let(status, Class::Raw, Box::new(read), Box::new(result));
            *term = Core::Let(
                v,
                f.repr.result.unwrap(),
                Box::new(std::mem::replace(term, Core::Unit)),
                Box::new(guard),
            );
        });
        if let Some(p) = fresh.projection.as_deref_mut() {
            p.copy_unit(&f.id, &worker);
        }
        copies.push(worker);
    }
    program.fns.extend(copies);
}

fn guarded_edge(term: &Core, f: &FnDef, target: GlobalId) -> Option<Core> {
    let Core::Let(v, class, rhs, rest) = term else {
        return None;
    };
    let Core::App(head, args) = rhs.as_ref() else {
        return None;
    };
    // A monomorphic copy can retain its original concrete instantiation
    // vector on the call. Preserve it together with the parameter layout.
    let Core::Global(id, ts) = head.as_ref() else {
        return None;
    };
    if Some(*class) != f.repr.result
        || args.len() != f.params.len()
        || *id != f.id
        || ts.iter().any(|c| c.is_param())
        || !matches!(fallthrough(*v, rest), Some(Core::Var(x)) if x == v)
    {
        return None;
    }
    let Core::Let(_, _, read, check) = rest.as_ref() else {
        return None;
    };
    if !matches!(read.as_ref(), Core::App(_, xs) if matches!(xs.as_slice(), [Core::Int(0)]))
        || !matches!(check.as_ref(), Core::If(_, yes, no)
            if matches!(yes.body.as_ref(), Core::Bubble) && matches!(no.body.as_ref(), Core::Var(x) if x == v))
    {
        return None;
    }
    Some(Core::App(
        Box::new(Core::Global(target, ts.clone())),
        args.clone(),
    ))
}

#[crate::grows_stack]
fn rewrite_returns(e: &mut Core, visit: &mut impl FnMut(&mut Core)) {
    let was_leaf = !matches!(e, Core::Let(..) | Core::If(..) | Core::Case { .. });
    visit(e);
    if was_leaf {
        return;
    }
    match e {
        Core::Let(_, _, _, body) => rewrite_returns(body, visit),
        Core::If(_, yes, no) => {
            rewrite_returns(&mut yes.body, visit);
            rewrite_returns(&mut no.body, visit);
        }
        Core::Case { alts, .. } => {
            for alt in alts {
                rewrite_returns(&mut alt.body, visit);
            }
        }
        _ => {}
    }
}
