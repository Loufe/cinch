// Specialize before evidence lowering, while operation identity, strict
// arguments and resumption classification are still available.
struct HandlerLoopBody {
    clauses: Vec<HoistedFn>,
    params: Vec<LocalId>,
    body: ECore,
    types: HashMap<LocalId, Ty>,
    classes: HashMap<LocalId, Class>,
}

fn closed_slot<'a>(slot: &ECore, units: &'a [HoistedFn]) -> Option<&'a HoistedFn> {
    let ECore::MkClos { fn_id, env } = slot else {
        return None;
    };
    units.iter().find(|f| {
        f.id == *fn_id
            && env.is_empty()
            && f.capture_prefix == 0
            && f.extra.is_empty()
            && f.poly.is_none()
            && !ecore_has_ev(&f.body)
    })
}

struct HandlerLoop<'a> {
    source: &'a GlobalId,
    target: &'a GlobalId,
    arity: usize,
    label: &'a EffLabel,
    slots: &'a [ECore],
    units: &'a [HoistedFn],
    edges: usize,
    replies: usize,
    payload: Option<LocalId>,
}

impl HandlerLoop<'_> {
    #[crate::grows_stack]
    fn lower(&mut self, e: &mut ECore, tail: bool, cx: &mut Checker) -> Option<()> {
        match e {
            ECore::Let(_, rhs, body) => {
                self.lower(rhs, false, cx)?;
                self.lower(body, tail, cx)?;
            }
            ECore::If(test, yes, no) if !ecore_has_ev(test) => {
                self.lower(&mut yes.body, tail, cx)?;
                self.lower(&mut no.body, tail, cx)?;
            }
            ECore::Case { scrut, alts } if !ecore_has_ev(scrut) => {
                for arm in alts {
                    self.lower(&mut arm.body, tail, cx)?;
                }
            }
            ECore::EffCheck(call, _) if tail => {
                let ECore::App(f, args) = call.as_ref() else {
                    return None;
                };
                if !matches!(f.as_ref(), ECore::Global(id, ts) if id == self.source && ts.is_empty())
                    || args.len() != self.arity
                    || args.iter().any(ecore_has_ev)
                {
                    return None;
                }
                *e = ECore::App(
                    Box::new(ECore::Global(self.target.clone(), vec![])),
                    args.clone(),
                );
                self.edges += 1;
            }
            ECore::Perform {
                label, slot, args, ..
            } if label == self.label && *slot != 0 => {
                let clause = closed_slot(self.slots.get(*slot)?, self.units)?;
                let (k, params) = clause.params.split_last()?;
                if params.len() != args.len() || args.iter().any(ecore_has_ev) {
                    return None;
                }
                // The checker has stripped tail invocations. Verify that
                // no use of the continuation survives before removing it.
                let mut ids = HashSet::new();
                collect_ecore_locals(&clause.body, &mut ids);
                if ids.contains(k) {
                    return None;
                }
                let mut locals = HashMap::new();
                for p in params {
                    note_local(*p, &mut locals, &mut cx.next_local);
                }
                assign_locals(&clause.body, &mut locals, &mut cx.next_local);
                for (old, new) in &locals {
                    if let Some(ty) = cx.local_tys.get(old).cloned() {
                        cx.local_tys.insert(*new, ty);
                    }
                    if let Some(c) = cx.local_cls.get(old).copied() {
                        cx.local_cls.insert(*new, c);
                    }
                }
                if let [p] = params {
                    self.payload = Some(locals[p]);
                }
                let mut reply = rewrite_locals(&clause.body, &locals);
                for (p, arg) in params.iter().zip(args.drain(..)).rev() {
                    reply = ECore::Let(locals[p], Box::new(arg), Box::new(reply));
                }
                *e = reply;
                self.replies += 1;
            }
            _ if !ecore_has_ev(e) => {}
            _ => return None,
        }
        Some(())
    }
}

impl Checker {
    fn specialize_handler_entry(
        &mut self,
        id: &GlobalId,
        body: &mut ECore,
        units: &mut Vec<HoistedFn>,
    ) -> Option<()> {
        let candidate = |term: &ECore| match term {
            ECore::HandleEvidence { .. } => true,
            ECore::App(f, _) => matches!(&**f, ECore::Global(id, ts)
                if ts.is_empty() && self.handler_loops.get(id).is_some_and(|d| !d.clauses.is_empty())),
            _ => false,
        };
        let ECore::If(test, yes, no) = body else {
            if !candidate(body) {
                return None;
            }
            let target = GlobalId::new(format!("{}$handled", id.symbol()));
            return self.specialize_handler_call(&target, body, units);
        };
        if !candidate(&yes.body) || !candidate(&no.body) || ecore_has_ev(test) {
            return None;
        }
        let target = GlobalId::new(format!("{}$handled", id.symbol()));
        // Commit both clones together. Keep the original selector and
        // branch weights, and never speculate either handled computation.
        let mut copies = units.clone();
        let mut a = yes.body.clone();
        let mut b = no.body.clone();
        self.specialize_handler_call(
            &GlobalId::new(format!("{}$yes", target.symbol())),
            &mut a,
            &mut copies,
        )?;
        self.specialize_handler_call(
            &GlobalId::new(format!("{}$no", target.symbol())),
            &mut b,
            &mut copies,
        )?;
        yes.body = a;
        no.body = b;
        *units = copies;
        Some(())
    }

    fn specialize_handler_call(
        &mut self,
        target: &GlobalId,
        body: &mut ECore,
        units: &mut Vec<HoistedFn>,
    ) -> Option<()> {
        match body {
            ECore::HandleEvidence { .. } => self.specialize_handler_loop(target, body, units),
            ECore::App(..) => self.apply_handler_wrapper(target, body, units),
            _ => None,
        }
    }

    fn specialize_handler_loop(
        &mut self,
        id: &GlobalId,
        body: &mut ECore,
        units: &mut Vec<HoistedFn>,
    ) -> Option<()> {
        let ECore::HandleEvidence {
            label,
            abort_mask: 0,
            capture_mask,
            handler,
            body: inner,
            body_ty,
            out_ty,
            ..
        } = body
        else {
            return None;
        };
        let ECore::App(_, slots) = handler.as_ref() else {
            return None;
        };
        let ret = closed_slot(slots.first()?, units)?;
        if !matches!((&ret.params[..], &ret.body), ([x], ECore::Var(y)) if x == y)
            || body_ty != out_ty
        {
            return None;
        }
        let mut entry = inner.as_ref();
        while let ECore::At(_, term) = entry {
            entry = term;
        }
        let ECore::EffCheck(call, _) = entry else {
            return None;
        };
        let ECore::App(f, args) = call.as_ref() else {
            return None;
        };
        let ECore::Global(source, ts) = f.as_ref() else {
            return None;
        };
        let original = self.handler_loops.get(source)?.clone();
        if !ts.is_empty() || args.len() != original.params.len() || args.iter().any(ecore_has_ev) {
            return None;
        }
        let target = id.clone();
        let mut reduced;
        let (clauses, pending) = if *capture_mask == 0 {
            (&units[..], None)
        } else {
            if slots.len() != 2 || !single_step(&original.body) {
                return None;
            }
            reduced = units.clone();
            let frame = split_return(&slots[1], &mut reduced)?;
            (&reduced[..], Some(frame))
        };
        let mut plan = HandlerLoop {
            source,
            target: &target,
            arity: args.len(),
            label,
            slots,
            units: clauses,
            edges: 0,
            replies: 0,
            payload: None,
        };
        let mut worker = original.body.clone();
        plan.lower(&mut worker, true, self)?;
        if plan.edges == 0 || plan.replies == 0 {
            return None;
        }
        let mut params = original.params.clone();
        let mut inputs = args.clone();
        if let Some((value, suffix, saved)) = pending {
            let (n, replay, empty) = match saved {
                Some(field) => save_returns(
                    self,
                    &target,
                    out_ty,
                    &mut worker,
                    value,
                    suffix,
                    field,
                    plan.payload?,
                )?,
                None => {
                    let (n, replay) =
                        count_returns(self, &target, out_ty, &mut worker, value, suffix)?;
                    (n, replay, depth_literal("0"))
                }
            };
            params.insert(0, n);
            inputs.insert(0, empty);
            units.push(replay);
        }
        self.record_body_dependency(&source.symbol(), None);
        self.local_tys.extend(original.types.clone());
        self.local_cls.extend(original.classes.clone());
        units.push(HoistedFn {
            id: target.clone(),
            params,
            capture_prefix: 0,
            closure_original: None,
            body: worker,
            extra: vec![],
            poly: None,
            result: Some(out_ty.clone()),
        });
        *body = ECore::App(Box::new(ECore::Global(target, vec![])), inputs);
        Some(())
    }

    // Substitute values only. Reconstruct the handled call with the
    // provider's checked label and slots and the caller's actual operands.
    fn apply_handler_wrapper(
        &mut self,
        id: &GlobalId,
        body: &mut ECore,
        units: &mut Vec<HoistedFn>,
    ) -> Option<()> {
        let ECore::App(f, args) = body else {
            return None;
        };
        let ECore::Global(wrapper, ts) = f.as_ref() else {
            return None;
        };
        let def = self.handler_loops.get(wrapper)?.clone();
        if !ts.is_empty() || args.len() != def.params.len() || def.clauses.is_empty() {
            return None;
        }
        let mut candidate = def.body.clone();
        let ECore::HandleEvidence { body: inner, .. } = &mut candidate else {
            return None;
        };
        let ECore::EffCheck(call, _) = inner.as_mut() else {
            return None;
        };
        let ECore::App(target, values) = call.as_mut() else {
            return None;
        };
        let ECore::Var(param) = target.as_ref() else {
            return None;
        };
        let idx = def.params.iter().position(|p| p == param)?;
        if !matches!(&args[idx], ECore::Global(_, tys) if tys.is_empty())
            || args.iter().enumerate().any(|(i, a)| {
                i != idx
                    && !matches!(
                        a,
                        ECore::Var(_)
                            | ECore::Int(_)
                            | ECore::ConstBig { .. }
                            | ECore::Bool(_)
                            | ECore::Unit
                    )
            })
        {
            return None;
        }
        **target = args[idx].clone();
        for arg in values {
            match arg {
                ECore::Var(p) => *arg = args[def.params.iter().position(|k| k == p)?].clone(),
                ECore::ConstBig { .. } | ECore::Int(_) | ECore::Bool(_) | ECore::Unit => {}
                _ => return None,
            }
        }
        let mut lifted = def.clauses.clone();
        self.local_tys.extend(def.types.clone());
        self.local_cls.extend(def.classes.clone());
        self.specialize_handler_loop(id, &mut candidate, &mut lifted)?;
        self.record_body_dependency(&wrapper.symbol(), None);
        units.extend(lifted.into_iter().skip(def.clauses.len()));
        *body = candidate;
        Some(())
    }
    fn remember_handler_loop(
        &mut self,
        id: &GlobalId,
        params: &[LocalId],
        body: &ECore,
        units: &[HoistedFn],
    ) {
        if params.is_empty() || !ecore_has_ev(body) {
            return;
        }
        let mut copy = body.clone();
        let mut work = vec![&mut copy];
        let (mut performs, mut recursive) = (false, false);
        for _ in 0..128 {
            let Some(node) = work.pop() else { break };
            // Only the speculative copy loses sites on operations and calls
            // that the closed-loop proof must eliminate. If it fails, ordinary
            // evidence lowering still sees every original trace location.
            if let ECore::At(_, inner) = node {
                if matches!(inner.as_ref(), ECore::Perform { .. } | ECore::EffCheck(..)) {
                    *node = std::mem::replace(inner.as_mut(), ECore::Unit);
                }
            }
            performs |= matches!(node, ECore::Perform { .. });
            recursive |= matches!(node, ECore::Global(g, _) if g == id);
            push_ecore_children(node, &mut work);
        }
        if !work.is_empty() {
            return;
        }
        let wrapper = matches!(&copy, ECore::HandleEvidence { body: inner, .. }
            if matches!(inner.as_ref(), ECore::EffCheck(call, _) if matches!(call.as_ref(), ECore::App(f, _) if matches!(f.as_ref(), ECore::Var(p) if params.contains(p)))));
        if !(wrapper || (units.is_empty() && performs && recursive)) {
            return;
        }
        let mut ids: HashSet<_> = params.iter().copied().collect();
        collect_ecore_locals(body, &mut ids);
        for f in units {
            ids.extend(f.params.iter().copied());
            collect_ecore_locals(&f.body, &mut ids);
        }
        self.handler_loops.insert(
            id.clone(),
            Arc::new(HandlerLoopBody {
                params: params.to_vec(),
                body: copy,
                clauses: units.to_vec(),
                types: ids
                    .iter()
                    .filter_map(|k| self.local_tys.get(k).map(|t| (*k, self.uni.zonk(t))))
                    .collect(),
                classes: ids
                    .iter()
                    .filter_map(|k| self.local_cls.get(k).map(|c| (*k, *c)))
                    .collect(),
            }),
        );
    }
}
// A closed suffix needs only a count. A suffix reading the unary
// operation argument needs the original payload at each pop.
fn split_return(
    slot: &ECore,
    units: &mut [HoistedFn],
) -> Option<(LocalId, ECore, Option<LocalId>)> {
    let ECore::MkClos { fn_id, env } = slot else {
        return None;
    };
    let f = units
        .iter_mut()
        .find(|f| f.id == *fn_id && env.is_empty() && f.capture_prefix == 0)?;
    let k = *f.params.last()?;
    let ECore::Let(value, rhs, rest) = &f.body else {
        return None;
    };
    let mut call = rhs.as_ref();
    while let ECore::At(_, inner) | ECore::EffCheck(inner, _) = call {
        call = inner;
    }
    let ECore::App(fun, args) = call else {
        return None;
    };
    if !matches!(fun.as_ref(), ECore::Var(id) if *id == k) || args.len() != 1 || ecore_has_ev(rest)
    {
        return None;
    }
    let mut free = vec![];
    free_locals(rest, &mut vec![*value], &mut free);
    let saved = match (&f.params[..], free.is_empty()) {
        (_, true) => None,
        ([p, _], false) if free.iter().all(|id| id == p) => Some(*p),
        _ => return None,
    };
    let result = (*value, *rest.clone(), saved);
    f.body = args[0].clone();
    Some(result)
}

fn depth_literal(digits: &str) -> ECore {
    ECore::ConstBig {
        nat: true,
        digits: digits.into(),
    }
}

fn depth_op(op: crate::core::NatOp, depth: LocalId, rhs: &str) -> ECore {
    ECore::App(
        Box::new(ECore::Prim(PrimOp::Nat(op))),
        vec![ECore::Var(depth), depth_literal(rhs)],
    )
}

fn count_returns(
    cx: &mut Checker,
    target: &GlobalId,
    result: &Ty,
    worker: &mut ECore,
    value: LocalId,
    suffix: ECore,
) -> Option<(LocalId, HoistedFn)> {
    use crate::core::{CmpOp, NatOp};
    let ECore::If(_, exit, step) = worker else {
        return None;
    };
    let ECore::Let(_, _, jump) = step.body.as_mut() else {
        return None;
    };
    let ECore::App(f, args) = jump.as_mut() else {
        return None;
    };
    // Only the argument-binding lets and one request can precede
    // this edge. A conditional request could push zero times.
    if !matches!(f.as_ref(), ECore::Global(id, _) if id == target) {
        return None;
    }
    let replay = GlobalId::new(format!("{}$replay", target.symbol()));
    let depth = cx.fresh_local();
    let remaining = cx.fresh_local();
    cx.note_local_ty(depth, &Ty::Nat);
    cx.note_local_ty(remaining, &Ty::Nat);
    args.insert(0, depth_op(NatOp::Add, depth, "1"));
    let invoke = |n, x| ECore::App(Box::new(ECore::Global(replay.clone(), vec![])), vec![n, x]);
    exit.body = Box::new(invoke(ECore::Var(depth), *exit.body.clone()));
    let empty = ECore::App(
        Box::new(ECore::Prim(PrimOp::Cmp {
            ty: Scalar::I64,
            op: CmpOp::Eq,
        })),
        vec![depth_op(NatOp::Cmp, remaining, "0"), ECore::Int(0)],
    );
    let pop = invoke(depth_op(NatOp::Sub, remaining, "1"), suffix);
    Some((
        depth,
        HoistedFn {
            id: replay,
            params: vec![remaining, value],
            capture_prefix: 0,
            closure_original: None,
            body: ECore::If(
                Box::new(empty),
                CBranch::new(ECore::Var(value)),
                CBranch::new(pop),
            ),
            extra: vec![],
            poly: None,
            result: Some(result.clone()),
        },
    ))
}

// Certify one unconditional perform and one recursive edge on the step
// branch before substituting the reply.
fn single_step(body: &ECore) -> bool {
    let ECore::If(test, exit, step) = body else {
        return false;
    };
    let ECore::Let(_, rhs, next) = step.body.as_ref() else {
        return false;
    };
    let mut request = rhs.as_ref();
    while let ECore::Let(_, arg, rest) = request {
        if ecore_has_ev(arg) {
            return false;
        }
        request = rest;
    }
    !ecore_has_ev(test)
        && !ecore_has_ev(&exit.body)
        && matches!(request, ECore::Perform { slot: 1, .. })
        && matches!(next.as_ref(), ECore::EffCheck(..))
}

// single_step proves there is one push on every recursive edge.
// Scope the strict request bindings over the jump so even a computed
// payload is evaluated once, before both the reply and the push.
fn save_returns(
    cx: &mut Checker,
    target: &GlobalId,
    result: &Ty,
    worker: &mut ECore,
    value: LocalId,
    suffix: ECore,
    field: LocalId,
    payload: LocalId,
) -> Option<(LocalId, HoistedFn, ECore)> {
    let (list_id, nil, cons, nil_tag, cons_tag) =
        cx.resolved_list_type_and_ctors(ast::Span::new(1, 1)).ok()?;
    if list_id != crate::known::LIST {
        return None;
    }
    let elem = cx.uni.zonk(cx.local_tys.get(&payload)?);
    let list = Ty::Adt(list_id.into(), vec![elem.clone()]);
    let stack = cx.fresh_local();
    let remaining = cx.fresh_local();
    let rest = cx.fresh_local();
    for p in [stack, remaining, rest] {
        cx.note_local_ty(p, &list);
    }
    let ECore::If(_, exit, step) = worker else {
        return None;
    };
    let ECore::Let(y, rhs, jump) = step.body.as_mut() else {
        return None;
    };
    let ECore::App(f, args) = jump.as_mut() else {
        return None;
    };
    if !matches!(f.as_ref(), ECore::Global(id, _) if id == target) {
        return None;
    }
    let cons = ECore::Ctor(cons, vec![elem.clone()]);
    args.insert(
        0,
        ECore::App(Box::new(cons), vec![ECore::Var(payload), ECore::Var(stack)]),
    );
    let mut prefix = vec![];
    let mut reply = rhs.as_ref();
    loop {
        let ECore::Let(id, arg, body) = reply else {
            return None;
        };
        prefix.push((*id, arg.clone()));
        reply = body;
        if *id == payload {
            break;
        }
    }
    let mut next = ECore::Let(*y, Box::new(reply.clone()), jump.clone());
    for (id, arg) in prefix.into_iter().rev() {
        next = ECore::Let(id, arg, Box::new(next));
    }
    *step.body = next;
    let replay = GlobalId::new(format!("{}$replay", target.symbol()));
    let invoke = |xs, x| {
        ECore::App(
            Box::new(ECore::Global(replay.clone(), vec![])),
            vec![ECore::Var(xs), x],
        )
    };
    exit.body = Box::new(invoke(stack, *exit.body.clone()));
    let body = ECore::Case {
        scrut: Box::new(ECore::Var(remaining)),
        alts: vec![
            CAlt {
                pat: CPat::con(nil_tag, vec![]),
                weight: None,
                body: Box::new(ECore::Var(value)),
            },
            CAlt {
                pat: CPat::con(cons_tag, vec![field, rest]),
                weight: None,
                body: Box::new(invoke(rest, suffix)),
            },
        ],
    };
    Some((
        stack,
        HoistedFn {
            id: replay,
            params: vec![remaining, value],
            capture_prefix: 0,
            closure_original: None,
            body,
            extra: vec![],
            poly: None,
            result: Some(result.clone()),
        },
        ECore::Ctor(nil, vec![elem]),
    ))
}
