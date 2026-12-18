//! Specialize a direct call only for arguments used as class receivers.
//! A definition shared by several instantiations must never acquire a
//! dictionary from whichever caller happened to be checked first.
use super::*;

// Lifted closures bind their captures with leading lets. The first
// two environment words hold the entry point and arity.
fn capture_slots(core: &CoreSlab, node: usize, root: u32) -> impl Iterator<Item = (usize, usize)> + '_ {
    let mut body = root as usize;
    std::iter::from_fn(move || {
        while core.tag[body] == CORE_LET {
            let projection = core.data_a[body] as usize;
            if core.tag[projection] != CORE_PROJ { break; }
            let env = core.data_a[projection] as usize;
            if core.tag[env] != CORE_LOCAL || core.data_a[env] != 0 { break; }
            let i = core.data_b[projection].checked_sub(2)?;
            if i >= core.aux[node] as u32 { break; }
            let value = core.extra[(core.data_b[node] + i) as usize] as usize;
            let slot = core.aux[body] as usize;
            body = core.data_b[body] as usize;
            if core.tag[value] == CORE_LOCAL { return Some((slot, value)); }
        }
        None
    })
}

struct Template {
    function: CoreFnMeta,
    receivers: Vec<usize>,
    callbacks: Vec<(usize, usize)>,
}

impl CallIndex {
    fn closure(&self, core: &CoreSlab, mut node: usize) -> Option<usize> {
        while core.tag[node] == CORE_LOCAL {
            let rhs = (*self.locals.get(&(core.data_a[node] as usize))?)?;
            if rhs >= node { return None; }
            node = rhs;
        }
        (core.tag[node] == CORE_CLOSURE).then_some(node)
    }

    pub(super) fn arguments(&self, core: &CoreSlab, mut node: usize) -> Vec<usize> {
        let mut args = Vec::new();
        while let Some(&Some(app)) = self.parents.get(&node) {
            args.push(core.data_b[app] as usize);
            node = app;
        }
        args
    }
}

fn template(classes: &ClassSlab, core: &CoreSlab, f: CoreFnMeta) -> Option<Template> {
    if let Some(callbacks) = classes.callback_params.get(&f.def_id) {
        let callbacks: Vec<_> = callbacks.iter().copied().filter(|&(slot, arity)| {
            if slot >= f.arity as usize { return false; }
            if arity > 0 { return true; }
            // A captured value supplies evidence immediately (arity zero).
            (f.node_start as usize..(f.node_start + f.node_count) as usize).any(|n| {
                core.tag[n] == CORE_CLOSURE && core.aux[n] != 0 &&
                    core.extra[core.data_b[n] as usize..][..core.aux[n] as usize].iter().any(|&v| {
                        core.tag[v as usize] == CORE_LOCAL && core.data_a[v as usize] as usize == slot
                    })
            })
        }).collect();
        if !callbacks.is_empty() {
            let mut receivers = classes.signatures.applied_receivers.get(&f.def_id).cloned().unwrap_or_default();
            receivers.retain(|&slot| slot < f.arity as usize);
            return Some(Template { function: f, receivers, callbacks });
        }
    }
    if let Some(slots) = classes.signatures.applied_receivers.get(&f.def_id) {
        let receivers: Vec<_> = slots.iter().copied().filter(|&s| s < f.arity as usize).collect();
        if !receivers.is_empty() {
            return Some(Template { function: f, receivers, callbacks: Vec::new() });
        }
    }
    let start = f.node_start as usize;
    let end = start + f.node_count as usize;
    let params = classes.signatures.parameters(f.def_id);
    let mut receivers = Vec::new();
    let mut calls = None;
    for n in start..end {
        // Lifted functions have their own parameter numbering. Their
        // nodes may be embedded in the enclosing function's range.
        if core.tag[n] == CORE_CLOSURE { return None; }
        if core.tag[n] != CORE_GLOBAL { continue; }
        let Some(&method) = classes.method(core.data_a[n]) else { continue };
        let index = calls.get_or_insert_with(|| CallIndex::new(core, &f));
        let args = index.arguments(core, n);
        for binding in method.slots(&classes.argument_slots) {
            let Some(&arg) = args.get(binding.slot) else { continue };
            if core.tag[arg] != CORE_LOCAL { continue; }
            let slot = core.data_a[arg] as usize;
            if slot < f.arity as usize && params.get(slot).copied().unwrap_or(0) == 0 {
                receivers.push(slot);
            }
        }
    }
    receivers.sort_unstable();
    receivers.dedup();
    (!receivers.is_empty()).then_some(Template { function: f, receivers, callbacks: Vec::new() })
}

fn copy_function(core: &mut CoreSlab, f: CoreFnMeta, id: u32) {
    let start = f.node_start as usize;
    let end = start + f.node_count as usize;
    let offset = core.tag.len() as u32 - f.node_start;
    let relocate = |node: u32| if node == NO_CORE { node } else { node + offset };
    let mut copy_args = |base: u32, count: u32| {
        let new = core.extra.len() as u32;
        for i in base..base + count {
            core.extra.push(relocate(core.extra[i as usize]));
        }
        new
    };
    for n in start..end {
        let tag = core.tag[n];
        let (mut a, mut b) = (core.data_a[n], core.data_b[n]);
        match CORE_LAYOUT[tag as usize] {
            CLAY_A => a = relocate(a),
            CLAY_B => b = relocate(b),
            CLAY_AB => (a, b) = (relocate(a), relocate(b)),
            CLAY_EXTRA if b != 0 => a = copy_args(a, b),
            CLAY_CLOSURE if core.aux[n] != 0 => b = copy_args(b, core.aux[n] as u32),
            _ => {}
        }
        core.tag.push(tag);
        core.rep.push(core.rep[n]);
        core.aux.push(core.aux[n]);
        core.data_a.push(a);
        core.data_b.push(b);
    }
    let lo = core.nominals.partition_point(|&(n, _)| n < f.node_start);
    let hi = core.nominals.partition_point(|&(n, _)| n < f.node_start + f.node_count);
    for i in lo..hi {
        let (node, target) = core.nominals[i];
        core.nominals.push((relocate(node), target));
    }
    core.fns.push(CoreFnMeta {
        def_id: id, name_hash: 0, root_core: relocate(f.root_core),
        node_start: f.node_start + offset, ..f
    });
}

struct Functions(Vec<usize>);

impl Functions {
    fn get(&self, core: &CoreSlab, id: u32) -> Option<CoreFnMeta> {
        core.fns.get(*self.0.get(id as usize)?).copied()
    }

    fn callback(&self, classes: &ClassSlab, core: &CoreSlab, caller: u32,
                arg: usize, arity: usize) -> Option<u64> {
        match core.tag[arg] {
            CORE_LOCAL => {
                let &(n, result) = classes.callback_results.get(&(caller, core.data_a[arg] as usize))?;
                (n == arity).then_some(result)
            }
            CORE_CLOSURE => {
                let body = self.get(core, core.data_a[arg])?;
                if body.arity as usize != arity + 1 { return None; }
                let mut index = CallIndex::new(core, &body);
                classes.argument_hash(core, &[], &mut index, body.root_core as usize)
            }
            _ => None,
        }
    }

    // Only copy a lifted body when a capture carries new evidence. The
    // closure still receives the actual callback in its original slot.
    fn propagate(&self, classes: &mut ClassSlab, hdr: &mut HeaderIndex, core: &mut CoreSlab, f: CoreFnMeta) {
        for node in f.node_start as usize..(f.node_start + f.node_count) as usize {
            if core.tag[node] != CORE_CLOSURE || core.aux[node] == 0 { continue; }
            let target = core.data_a[node];
            let Some(child) = self.get(core, target) else { continue };
            let captures: Vec<_> = capture_slots(core, node, child.root_core)
                .filter_map(|(slot, value)| {
                    let outer = core.data_a[value] as usize;
                    Some((slot, *classes.callback_results.get(&(f.def_id, outer))?))
                })
                .collect();
            if captures.is_empty() { continue; }
            let id = clone_definition(hdr, target, child.arity);
            for (slot, key) in captures {
                classes.callback_results.insert((id, slot), key);
            }
            copy_function(core, child, id);
            core.data_a[node] = id;
        }
    }
}

fn clone_definition(hdr: &mut HeaderIndex, target: u32, arity: u16) -> u32 {
    let id = hdr.defs.len() as u32;
    let mut def = hdr.defs[target as usize];
    def.def_id = id;
    def.arity = arity;
    def.name_hash = 0;
    hdr.defs.push(def);
    id
}

struct Request {
    premise: Option<(DictGoalQuery, u32)>,
    node: usize,
    template: usize,
    keys: Vec<u64>,
}

fn requests(classes: &ClassSlab, core: &CoreSlab, f: &CoreFnMeta,
            methods: &HashMap<(u32, u64, u64), (u32, u32)>, by_def: &[u32], templates: &[Template], functions: &Functions) -> Vec<Request> {
    let mut result = Vec::new();
    let mut calls = None;
    for n in f.node_start as usize..(f.node_start + f.node_count) as usize {
        if core.tag[n] != CORE_GLOBAL { continue; }
        let callee = core.data_a[n];
        let Some(&direct) = by_def.get(callee as usize) else { continue };
        let mut premise = None;
        let id = if direct != u32::MAX { direct } else {
            let Some(&method) = classes.method(callee) else { continue };
            if methods.is_empty() || classes.classes[method.class_id as usize].arity != 1 { continue; }
            let index = calls.get_or_insert_with(|| CallIndex::new(core, f));
            if !index.owns(n) { continue; }
            let args = index.arguments(core, n);
            let Some(q) = classes.infer_method_arguments(core, classes.signatures.parameters(f.def_id),
                n, method, &args, index) else { continue };
            let Some(&(head, count)) = classes.applications.get(&q.arg_hashes[0]) else { continue };
            let key = generic_head(head, count);
            if key == q.arg_hashes[0] { continue; }
            let Some(&(target, inst)) = methods.get(&(method.class_id, method.name_hash, key)) else { continue };
            premise = Some((q, inst));
            by_def[target as usize]
        };
        let Some(t) = templates.get(id as usize) else { continue };
        let index = calls.get_or_insert_with(|| CallIndex::new(core, f));
        let args = index.arguments(core, n);
        if args.len() != t.function.arity as usize { continue; }
        let params = classes.signatures.parameters(f.def_id);
        // Captures and direct method receivers use the same constraint.
        // A pattern-bound value can inherit it from another argument
        // sharing the binder, such as a collection of those values.
        let mut receiver = |slot: usize| {
            if let Some(key) = classes.argument_hash(core, params, index, args[slot]) {
                // An open application cannot supply new element evidence.
                // Keep the original edge for a later concrete clone.
                if classes.applications.get(&key).is_some_and(|&(head, count)| key == generic_head(head, count))
                    && classes.signatures.parameters(t.function.def_id).get(slot) == Some(&key) {
                    return None;
                }
                return Some(key);
            }
            let mut key = 0;
            if let Some(sources) = classes.signatures.receivers.get(&(t.function.def_id, slot)) {
                for source in sources {
                    let Some(&arg) = args.get(source.slot) else { continue };
                    if let Some(other) = classes.source_type(core, params, index, arg, source) {
                        key = classes.common_type(key, other)?;
                    }
                }
            }
            (key != 0).then_some(key)
        };
        let Some(mut keys) = t.receivers.iter().copied().map(&mut receiver)
            .collect::<Option<Vec<_>>>() else { continue };
        for &(slot, arity) in &t.callbacks {
            let key = if arity == 0 { receiver(slot) }
                else { functions.callback(classes, core, f.def_id, args[slot], arity) };
            let Some(key) = key else { break };
            keys.push(key);
        }
        if keys.len() != t.receivers.len() + t.callbacks.len() { continue; }
        result.push(Request { premise, node: n, template: id as usize, keys });
    }
    result
}

// A literal closure belongs to one site. Resolve its inputs from the
// caller before specializing calls inside its independently numbered body.
fn infer_inputs(classes: &mut ClassSlab, core: &CoreSlab, functions: &Functions) {

    let evidence: Vec<_> = core.fns.par_iter().flat_map_iter(|f| {
        let start = f.node_start as usize;
        let end = start + f.node_count as usize;
        let mut found = Vec::new();
        if !core.tag[start..end].contains(&CORE_CLOSURE) { return found; }
        let mut calls = None;
        for n in start..end {
            if !matches!(core.tag[n], CORE_CLOSURE | CORE_GLOBAL) { continue; }
            let target = core.data_a[n];
            let params = classes.signatures.parameters(f.def_id);
            let mut direct = Vec::new();
            let (inputs, args, index) = if core.tag[n] == CORE_CLOSURE {
                if core.aux[n] == 0 { continue; }
                let Some(child) = functions.get(core, target) else { continue };
                let index = calls.get_or_insert_with(|| CallIndex::new(core, f));
                if !index.owns(n) { continue; }
                for (slot, value) in capture_slots(core, n, child.root_core) {
                    if let Some(ty) = classes.argument_hash(core, params, index, value).filter(|&ty| ty != 0) {
                        found.push((child.def_id, child.arity, slot, ty));
                    }
                }
                // A partially applied function forwards captured arguments
                // through projections of its environment. Recover their
                // original expressions in the enclosing scope.
                let mut head = child.root_core as usize;
                while core.tag[head] == CORE_APP {
                    let arg = core.data_b[head] as usize;
                    head = core.data_a[head] as usize;
                    if core.tag[arg] == CORE_LOCAL { continue; }
                    if core.tag[arg] != CORE_PROJ { break; }
                    let env = core.data_a[arg] as usize;
                    if core.tag[env] != CORE_LOCAL || core.data_a[env] != 0 { break; }
                    let Some(offset) = core.data_b[arg].checked_sub(2) else { break };
                    if offset >= u32::from(core.aux[n]) { break; }
                    direct.push(core.extra[(core.data_b[n] + offset) as usize] as usize);
                }
                if core.tag[head] != CORE_GLOBAL || direct.len() != core.aux[n] as usize { continue; }
                let Some(inputs) = classes.signatures.inputs.get(&core.data_a[head]) else { continue };
                direct.reverse();
                (inputs, direct, index)
            } else {
                let Some(inputs) = classes.signatures.inputs.get(&target) else { continue };
                let index = calls.get_or_insert_with(|| CallIndex::new(core, f));
                if !index.owns(n) { continue; }
                (inputs, index.arguments(core, n), index)
            };
            for input in inputs {
                let Some(&value) = args.get(input.callback) else { continue };
                let Some(closure) = index.closure(core, value) else { continue };
                let Some(child) = functions.get(core, core.data_a[closure]) else { continue };
                let slot = input.input + 1; // slot zero holds the environment
                if slot >= child.arity as usize { continue; }
                let ty = match &input.source {
                    signatures::InputType::Declared(ty) => *ty,
                    signatures::InputType::Inferred(source) => {
                        let Some(&arg) = args.get(source.slot) else { continue };
                        let Some(ty) = classes.source_type(core, params, index, arg, source) else { continue };
                        ty
                    }
                };
                found.push((child.def_id, child.arity, slot, ty));
            }
        }
        found
    }).collect();
    let mut resolved = HashMap::new();
    for (id, arity, slot, ty) in evidence {
        let entry = resolved.entry((id, arity, slot)).or_insert(Some(0));
        *entry = entry.and_then(|prior| classes.common_type(prior, ty));
    }
    for ((id, arity, slot), key) in resolved {
        let Some(ty) = key else { continue };
        if slot >= arity as usize {
            classes.callback_results.insert((id, slot), (0, ty));
            continue;
        }
        if classes.signatures.parameters(id).is_empty() {
            classes.signatures.allocate(id, arity as usize, 0);
        }
        classes.signatures.parameters_mut(id)[slot] = ty;
    }
}

pub(super) fn specialize(classes: &mut ClassSlab, hdr: &mut HeaderIndex, core: &mut CoreSlab) {
    let mut functions = Functions(vec![usize::MAX; hdr.defs.len()]);
    for (i, f) in core.fns.iter().enumerate() { functions.0[f.def_id as usize] = i; }
    infer_inputs(classes, core, &functions);
    resolve_fields(classes, hdr, core);
    let templates: Vec<_> = core.fns.par_iter().filter(|f| f.arity > 0
        && (hdr.defs[f.def_id as usize].decl_tag == AST_DECL_VAL_DEF
            || classes.signatures.applied_receivers.contains_key(&f.def_id)))
        .filter_map(|&f| template(classes, core, f)).collect();
    if templates.is_empty() { return; }
    let mut by_def = vec![u32::MAX; hdr.defs.len()];
    for (i, t) in templates.iter().enumerate() {
        by_def[t.function.def_id as usize] = i as u32;
    }

    // Only materialize method bodies that have a proven dictionary and
    // are actually called. Multiple call sites share the same clone.
    let mut methods = HashMap::new();
    for row in &classes.instances {
        if !classes.projected_premises.contains_key(&row.inst_id) { continue; }
        let start = row.impl_start as usize;
        for imp in &classes.inst_impls[start..][..row.impl_len as usize] {
            if let Some(id) = imp.body_def {
                if !functions.get(core, id).is_some_and(|f| standalone_body(core, &f)) { continue; }
                methods.insert((row.class_id, imp.method_hash, row.head_hashes[0]), (id, row.inst_id));
            }
        }
    }

    // Gather the immutable call sites in parallel. Scatter in function
    // order for deterministic IDs. Only the newly emitted functions need
    // another pass, and a recursive call reuses its interned definition.
    let mut instances = HashMap::new();
    let mut next = 0;
    while next < core.fns.len() {
        let pending: Vec<_> = core.fns[next..].par_iter()
            .flat_map_iter(|f| requests(classes, core, f, &methods, &by_def, &templates, &functions)).collect();
        next = core.fns.len();
        classes.close_instance_premises(pending.iter().filter_map(|r| r.premise.map(|(q, _)| q.arg_hashes[0])));
        let mut table = SoaDictTable::with_capacity(32);
        for request in pending {
            if let Some((query, inst)) = request.premise {
                if classes.resolve_goal_tabled(query, &mut table) != DictResolveResult::Solved(inst) { continue; }
            }
            let t = &templates[request.template];
            let target = t.function.def_id;
            if core.data_a[request.node] != target && classes.method(core.data_a[request.node]).is_none() { continue; }
            let entry = instances.entry((target, request.keys));
            let id = *entry.or_insert_with_key(|(_, keys)| {
                let id = clone_definition(hdr, target, t.function.arity);
                let types = classes.signatures.specialize(target, id, t.function.arity as usize);
                for (&slot, &key) in t.receivers.iter().zip(keys) { types[slot] = key; }
                for (&(slot, arity), &key) in t.callbacks.iter().zip(&keys[t.receivers.len()..]) {
                    classes.callback_results.insert((id, slot), (arity, key));
                    if classes.signatures.returned_callbacks.get(&target) == Some(&slot) {
                        if let Some(&(head, count)) = classes.applications.get(&key) {
                            let generic = generic_head(head, count);
                            classes.applications.insert(generic, (head, count));
                            classes.signatures.set_result(id, generic);
                        }
                    }
                }
                copy_function(core, t.function, id);
                if !t.callbacks.is_empty() {
                    let copy = *core.fns.last().unwrap();
                    functions.propagate(classes, hdr, core, copy);
                }
                id
            });
            core.data_a[request.node] = id;
        }
    }
}
