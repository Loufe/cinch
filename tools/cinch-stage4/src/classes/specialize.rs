//! Specialize a direct call only for arguments used as class receivers.
//! A definition shared by several instantiations must never acquire a
//! dictionary from whichever caller happened to be checked first.
use super::*;

struct Template {
    function: CoreFnMeta,
    receivers: Vec<usize>,
}

impl CallIndex {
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
    let start = f.node_start as usize;
    let end = start + f.node_count as usize;
    let params = classes.parameter_types.get(&f.def_id);
    let mut receivers = Vec::new();
    let mut calls = None;
    for n in start..end {
        // Lifted functions have their own parameter numbering. Their
        // nodes may be embedded in the enclosing function's range.
        if core.tag[n] == CORE_CLOSURE { return None; }
        if core.tag[n] != CORE_GLOBAL { continue; }
        let Some(&mid) = classes.methods_by_def.get(&core.data_a[n]) else { continue };
        let index = calls.get_or_insert_with(|| CallIndex::new(core, &f));
        let args = index.arguments(core, n);
        for binding in classes.methods[mid].slots(&classes.argument_slots) {
            let Some(&arg) = args.get(binding.slot) else { continue };
            if core.tag[arg] != CORE_LOCAL { continue; }
            let slot = core.data_a[arg] as usize;
            if slot < f.arity as usize && params.and_then(|p| p.get(slot)).copied().unwrap_or(0) == 0 {
                receivers.push(slot);
            }
        }
    }
    receivers.sort_unstable();
    receivers.dedup();
    (!receivers.is_empty()).then_some(Template { function: f, receivers })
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
            CLAY_CLOSURE => unreachable!("templates exclude nested closures"),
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

struct Request {
    node: usize,
    template: usize,
    keys: Vec<u64>,
}

fn requests(classes: &ClassSlab, core: &CoreSlab, f: &CoreFnMeta,
            by_def: &[u32], templates: &[Template]) -> Vec<Request> {
    let mut result = Vec::new();
    let mut calls = None;
    for n in f.node_start as usize..(f.node_start + f.node_count) as usize {
        if core.tag[n] != CORE_GLOBAL { continue; }
        let Some(&id) = by_def.get(core.data_a[n] as usize) else { continue };
        let Some(t) = templates.get(id as usize) else { continue };
        let index = calls.get_or_insert_with(|| CallIndex::new(core, f));
        let args = index.arguments(core, n);
        if args.len() != t.function.arity as usize { continue; }
        let params = classes.parameter_types.get(&f.def_id).map_or(&[][..], Vec::as_slice);
        let Some(keys) = t.receivers.iter().map(|&s| classes.argument_hash(core, params, index, args[s]))
            .collect::<Option<Vec<_>>>() else { continue };
        result.push(Request { node: n, template: id as usize, keys });
    }
    result
}

pub(super) fn specialize(classes: &mut ClassSlab, hdr: &mut HeaderIndex, core: &mut CoreSlab) {
    let templates: Vec<_> = core.fns.par_iter().filter(|f| f.arity > 0
        && hdr.defs[f.def_id as usize].decl_tag == AST_DECL_VAL_DEF)
        .filter_map(|&f| template(classes, core, f)).collect();
    if templates.is_empty() { return; }
    let mut by_def = vec![u32::MAX; hdr.defs.len()];
    for (i, t) in templates.iter().enumerate() {
        by_def[t.function.def_id as usize] = i as u32;
    }

    // Gather the immutable call sites in parallel. Scatter in function
    // order for deterministic IDs. Only the newly emitted functions need
    // another pass, and a recursive call reuses its interned definition.
    let mut instances = HashMap::new();
    let mut next = 0;
    while next < core.fns.len() {
        let pending: Vec<_> = core.fns[next..].par_iter()
            .flat_map_iter(|f| requests(classes, core, f, &by_def, &templates)).collect();
        next = core.fns.len();
        for request in pending {
            let t = &templates[request.template];
            let target = t.function.def_id;
            if core.data_a[request.node] != target { continue; }
            let entry = instances.entry((target, request.keys));
            let id = *entry.or_insert_with_key(|(_, keys)| {
                let id = hdr.defs.len() as u32;
                let mut types = classes.parameter_types.get(&target).cloned().unwrap_or_default();
                types.resize(t.function.arity as usize, 0);
                for (&slot, &key) in t.receivers.iter().zip(keys) { types[slot] = key; }
                classes.parameter_types.insert(id, types);
                let mut def = hdr.defs[target as usize];
                def.def_id = id;
                def.name_hash = 0;
                hdr.defs.push(def);
                copy_function(core, t.function, id);
                id
            });
            core.data_a[request.node] = id;
        }
    }
}
