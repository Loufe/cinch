//! Specialization of callbacks in evidence-lowered workers.
use super::*;

struct Callback {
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
            specs.callbacks.contains(&f.id.0)
                && f.prim.is_none()
                && f.ctor.is_none()
                && !f.meta.prim_body
                && f.hints.inline != Some(crate::core::InlineHint::Never)
                && matches!(f.body, Core::Let(..) | Core::If(..))
                && nodes(&f.body) <= 128
                && !carries_quote(&f.body)
                && !carries_count_ops(&f.body)
                && !carries_join(&f.body)
        })
        .map(|f| {
            (
                f.id.0,
                Callback {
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
        if !specs.workers.contains(&f.id.0) {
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

fn fuse(
    term: &Core,
    callbacks: &HashMap<crate::core::InternedStr, Callback>,
    isa: u64,
    tables: &Tables,
    classes: &HashMap<LocalId, Class>,
    fresh: &mut Fresh,
) -> Option<Core> {
    let Core::Let(id, _, rhs, rest) = term else {
        return None;
    };
    let Core::App(head, args) = rhs.as_ref() else {
        return None;
    };
    let Core::Global(name, _) = head.as_ref() else {
        return None;
    };
    let cb = callbacks.get(&name.0)?;
    if args.len() != cb.arity || isa & cb.isa != cb.isa {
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
        let &(tag, _) = tables.ctors.get(name.0.as_str())?;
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
                .get(id.0.as_str())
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
    let bubble = |e: &Core| matches!(e, Core::Bubble | Core::Zero(_));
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
