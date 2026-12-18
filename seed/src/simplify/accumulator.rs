//! Tail recursion modulo a primitive monoid. Only operate after inlining
//! has exposed the actual operation. An opaque method proves nothing.
use super::*;

fn recursive(e: &Core, id: GlobalId, child: LocalId) -> bool {
    matches!(e, Core::App(h, xs)
        if matches!(h.as_ref(), Core::Global(g, ts) if *g == id && ts.is_empty())
        && matches!(xs.as_slice(), [Core::Var(v)] if *v == child))
}

fn pending(e: &Core, id: GlobalId, x: LocalId, child: LocalId) -> Option<NatOp> {
    let (body, result) = match e {
        Core::Let(v, Class::TObj, rhs, body) if recursive(rhs, id, child) && *v != x => {
            (body.as_ref(), Some(*v))
        }
        _ => (e, None),
    };
    let Core::App(head, args) = body else {
        return None;
    };
    let Core::Prim(PrimOp::Nat(op)) = head.as_ref() else {
        return None;
    };
    let [Core::Var(field), rest] = args.as_slice() else {
        return None;
    };
    let same = match result {
        Some(v) => matches!(rest, Core::Var(r) if *r == v),
        None => recursive(rest, id, child),
    };
    (same && *field == x).then_some(*op)
}

fn plan(f: &FnDef) -> Option<(NatOp, usize, usize)> {
    if !f.meta.pure
        || f.prim.is_some()
        || f.ctor.is_some()
        || f.repr.tparams != 0
        || !f.meta.linear.is_empty()
        || f.params.len() != 1
        || f.repr.params != [Class::Obj]
        || f.repr.result != Some(Class::TObj)
    {
        return None;
    }
    let Core::Case { scrut, alts } = &f.body else {
        return None;
    };
    let [base, step] = alts.as_slice() else {
        return None;
    };
    if !matches!(scrut.as_ref(), Core::Var(LocalId(0)))
        || !matches!(&base.pat, CPat::Con {fields, ..} if fields.is_empty())
    {
        return None;
    }
    let Core::ConstBig { nat: true, digits } = base.body.as_ref() else {
        return None;
    };
    let CPat::Con {
        fields, classes, ..
    } = &step.pat
    else {
        return None;
    };
    if fields.len() != 2 {
        return None;
    }
    let (x, child) = match classes.as_slice() {
        [Class::TObj, Class::Obj] => (0, 1),
        [Class::Obj, Class::TObj] => (1, 0),
        _ => return None,
    };
    match pending(&step.body, f.id, fields[x], fields[child])? {
        NatOp::Add if digits.as_str() == "0" => Some((NatOp::Add, x, child)),
        NatOp::Mul if digits.as_str() == "1" => Some((NatOp::Mul, x, child)),
        _ => None,
    }
}

pub(super) fn lower(program: &mut Program, fresh: &mut Fresh) {
    let mut symbols: HashSet<_> = program.fns.iter().map(|f| f.id).collect();
    let mut workers = Vec::new();
    for f in &mut program.fns {
        let Some((op, x, child)) = plan(f) else {
            continue;
        };
        let target = GlobalId::new(format!("{}#acc", f.id.0));
        if !symbols.insert(target) {
            continue;
        }
        let mut worker = f.clone();
        worker.id = target;
        worker.params.push("#acc".into());
        worker.repr.params.push(Class::TObj);
        worker.repr.value_params.resize(2, None);
        // A nonempty prefix can invalidate the original return bounds.
        worker.meta.contract = Default::default();
        worker.meta.contract.params.resize(2, Default::default());
        worker.meta.pure_arrows.clear();
        // Reserve parameter 1 even if the original arm bound it.
        let mut renames = HashMap::from([(LocalId(0), LocalId(0))]);
        rename_binders(&mut worker.body, &mut renames, fresh);
        let Core::Case { alts, .. } = &mut worker.body else {
            unreachable!()
        };
        let [base, step] = alts.as_mut_slice() else {
            unreachable!()
        };
        let CPat::Con { fields, .. } = &step.pat else {
            unreachable!()
        };
        let acc = Core::Var(LocalId(1));
        let identity = std::mem::replace(&mut *base.body, acc.clone());
        let next = Core::App(
            Box::new(Core::Prim(PrimOp::Nat(op))),
            vec![acc, Core::Var(fields[x])],
        );
        let call = |xs, prefix| Core::App(Box::new(Core::Global(target, vec![])), vec![xs, prefix]);
        *step.body = call(Core::Var(fields[child]), next);
        f.body = call(Core::Var(LocalId(0)), identity);
        if let Some(p) = fresh.projection.as_deref_mut() {
            p.project_unit(&f.id, &worker.id, worker.params.len(), &renames);
        }
        workers.push(worker);
    }
    program.fns.extend(workers);
}
