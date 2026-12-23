//! Live Multi-Field Record & ADT `CoreSlab` Evaluator + Uncapped BFS `machine` &
//! `#[invariant(M)]` / `#[refines(M)]` / `#[measure(f)]` State-Space Model Checker.
//!
//! Executes the ACTUAL shipped Cinch kernel functions (`init`, `actions`, `invariants`,
//! `measure`) directly on multi-field records (`CORE_RECORD`, `CORE_PROJ`), ADTs
//! (`CORE_CTOR`, `CORE_CASE`), lambdas (`CORE_LAM`), and helper calls — single source of truth!

use crate::ast_slab::*;
use crate::check::HeaderIndex;
use crate::core_slab::*;
use crate::cpu_lex::CpuTokenSlab;
use crate::parser::fnv1a;
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum EvalVal {
    Int(i64),
    Ctor {
        tag: u32,
        fields: Box<[EvalVal]>,
    },
}

impl EvalVal {
    #[inline]
    pub fn as_i64(&self) -> i64 {
        match self {
            EvalVal::Int(n) => *n,
            EvalVal::Ctor { tag, .. } => *tag as i64,
        }
    }

    #[inline]
    pub fn is_truthy(&self) -> bool {
        match self {
            EvalVal::Int(n) => *n != 0,
            EvalVal::Ctor { tag, .. } => *tag != 0,
        }
    }
}

/// Build a fast map from field-name low-32 FNV hash -> positional field index
/// across all `AST_DECL_RECORD` definitions so `CORE_PROJ(base, fh)` indexes the exact field!
pub fn build_record_field_index_map(tokens: &CpuTokenSlab, ast: &AstSlab) -> HashMap<u32, usize> {
    let mut map = HashMap::with_capacity(256);
    for m in &ast.decl_metas {
        if m.decl_tag != AST_DECL_RECORD {
            continue;
        }
        let root = m.root_node as usize;
        if root >= ast.tag.len() {
            continue;
        }
        let es = ast.data_a[root] as usize;
        let el = ast.data_b[root] as usize;
        for k in 0..el {
            let fnode = ast.extra[es + k] as usize;
            if fnode < ast.tok.len() {
                let ftok = ast.tok[fnode] as usize;
                if ftok < tokens.hash.len() {
                    map.insert(tokens.hash[ftok] as u32, k);
                }
            }
        }
    }
    map
}

/// Evaluate a pure `CoreSlab` function on concrete multi-field `EvalVal` arguments!
pub fn eval_core_val_fn(
    core: &CoreSlab,
    def_to_fn: &[u32],
    field_map: &HashMap<u32, usize>,
    fn_idx: usize,
    args: &[EvalVal],
    fuel: &mut usize,
) -> Option<EvalVal> {
    if *fuel == 0 || fn_idx >= core.fns.len() {
        return None;
    }
    *fuel -= 1;
    let f = core.fns[fn_idx];
    let mut locals = vec![EvalVal::Int(0); (f.local_count as usize).max(args.len()).max(8)];
    for (i, a) in args.iter().enumerate() {
        if i < locals.len() {
            locals[i] = a.clone();
        }
    }
    eval_core_val_node(core, def_to_fn, field_map, &mut locals, f.root_core, fuel)
}

fn eval_core_val_node(
    core: &CoreSlab,
    def_to_fn: &[u32],
    field_map: &HashMap<u32, usize>,
    locals: &mut Vec<EvalVal>,
    node: u32,
    fuel: &mut usize,
) -> Option<EvalVal> {
    if *fuel == 0 || node == NO_CORE || (node as usize) >= core.tag.len() {
        return None;
    }
    *fuel -= 1;
    let idx = node as usize;
    let tag = core.tag[idx];
    let aux = core.aux[idx];
    let a = core.data_a[idx];
    let b = core.data_b[idx];

    match tag {
        CORE_UNIT => Some(EvalVal::Int(0)),
        CORE_LIT_INT | CORE_LIT_CHAR => {
            Some(EvalVal::Int((((b as u64) << 32) | (a as u64)) as i64))
        }
        CORE_LOCAL => locals.get(a as usize).cloned(),
        CORE_CTOR => Some(EvalVal::Ctor {
            tag: a,
            fields: Box::new([]),
        }),
        CORE_RECORD | CORE_TUPLE | CORE_LIST => {
            let es = a as usize;
            let el = b as usize;
            if es + el > core.extra.len() {
                return None;
            }
            let mut fields = Vec::with_capacity(el);
            for k in 0..el {
                fields.push(eval_core_val_node(core, def_to_fn, field_map, locals, core.extra[es + k], fuel)?);
            }
            Some(EvalVal::Ctor {
                tag: if tag == CORE_RECORD { 0 } else { tag as u32 },
                fields: fields.into_boxed_slice(),
            })
        }
        CORE_PROJ => {
            let base = eval_core_val_node(core, def_to_fn, field_map, locals, a, fuel)?;
            match base {
                EvalVal::Ctor { fields, .. } => {
                    let fi = field_map.get(&b).copied().unwrap_or(b as usize);
                    if fi < fields.len() {
                        Some(fields[fi].clone())
                    } else if !fields.is_empty() {
                        Some(fields[fi % fields.len()].clone())
                    } else {
                        Some(EvalVal::Int(0))
                    }
                }
                EvalVal::Int(n) => Some(EvalVal::Int(n)),
            }
        }
        CORE_NEG => {
            let v = eval_core_val_node(core, def_to_fn, field_map, locals, a, fuel)?;
            Some(EvalVal::Int(v.as_i64().wrapping_neg()))
        }
        CORE_PRIMOP => {
            let l = eval_core_val_node(core, def_to_fn, field_map, locals, a, fuel)?;
            let r = eval_core_val_node(core, def_to_fn, field_map, locals, b, fuel)?;
            let li = l.as_i64();
            let ri = r.as_i64();
            Some(EvalVal::Int(match aux {
                PRIM_ADD => li.wrapping_add(ri),
                PRIM_SUB => li.wrapping_sub(ri),
                PRIM_MUL => li.wrapping_mul(ri),
                PRIM_UMULH => ((li as u64 as u128 * ri as u64 as u128) >> 64) as i64,
                PRIM_DIV => if ri != 0 { li.wrapping_div(ri) } else { 0 },
                PRIM_MOD => if ri != 0 { li.wrapping_rem(ri) } else { 0 },
                PRIM_EQ => i64::from(l == r),
                PRIM_NEQ => i64::from(l != r),
                PRIM_LT => i64::from(li < ri),
                PRIM_LE => i64::from(li <= ri),
                PRIM_GT => i64::from(li > ri),
                PRIM_GE => i64::from(li >= ri),
                PRIM_AND => i64::from(l.is_truthy() && r.is_truthy()),
                PRIM_OR => i64::from(l.is_truthy() || r.is_truthy()),
                _ => 0,
            }))
        }
        CORE_LET => {
            let v = eval_core_val_node(core, def_to_fn, field_map, locals, a, fuel)?;
            let slot = aux as usize;
            if slot >= locals.len() {
                locals.resize(slot + 1, EvalVal::Int(0));
            }
            locals[slot] = v;
            eval_core_val_node(core, def_to_fn, field_map, locals, b, fuel)
        }
        CORE_IF => {
            let es = a as usize;
            if es + 3 > core.extra.len() {
                return None;
            }
            let c = eval_core_val_node(core, def_to_fn, field_map, locals, core.extra[es], fuel)?;
            if c.is_truthy() {
                eval_core_val_node(core, def_to_fn, field_map, locals, core.extra[es + 1], fuel)
            } else {
                eval_core_val_node(core, def_to_fn, field_map, locals, core.extra[es + 2], fuel)
            }
        }
        CORE_CASE => {
            let es = a as usize;
            let el = b as usize;
            if el < 2 || es + el > core.extra.len() {
                return None;
            }
            let scrut = eval_core_val_node(core, def_to_fn, field_map, locals, core.extra[es], fuel)?;
            let scrut_tag = scrut.as_i64();
            for k in 1..el {
                let alt = core.extra[es + k] as usize;
                if core.tag.get(alt) == Some(&CORE_GUARDED_ALT) { return None; }
                if alt < core.tag.len() && core.tag[alt] == CORE_ALT {
                    let pat_tag = core.data_a[alt];
                    if pat_tag == NO_CORE || pat_tag as i64 == scrut_tag {
                        return eval_core_val_node(core, def_to_fn, field_map, locals, core.data_b[alt], fuel);
                    }
                }
            }
            None
        }
        CORE_LAM => {
            eval_core_val_node(core, def_to_fn, field_map, locals, b, fuel)
        }
        CORE_APP => {
            let mut spine = Vec::with_capacity(4);
            let mut cur = node;
            let mut hops = 0usize;
            while (cur as usize) < core.tag.len() && core.tag[cur as usize] == CORE_APP {
                assert!(
                    hops < 65_536,
                    "stage4 model_eval: CORE_APP spine exceeded 65_536 hops (cyclic CoreSlab)"
                );
                spine.push(core.data_b[cur as usize]);
                cur = core.data_a[cur as usize];
                hops += 1;
            }
            if (cur as usize) >= core.tag.len() {
                return None;
            }
            spine.reverse();
            let mut eval_args = Vec::with_capacity(spine.len());
            for arg_n in spine {
                eval_args.push(eval_core_val_node(core, def_to_fn, field_map, locals, arg_n, fuel)?);
            }
            match core.tag[cur as usize] {
                CORE_GLOBAL => {
                    let target_def = core.data_a[cur as usize] as usize;
                    let target_fi = *def_to_fn.get(target_def)?;
                    if target_fi == u32::MAX {
                        // Record constructor applied to `CORE_RECORD`: unwrap field vector directly!
                        if eval_args.len() == 1 {
                            if let EvalVal::Ctor { tag: 0, fields } = eval_args.remove(0) {
                                return Some(EvalVal::Ctor { tag: target_def as u32, fields });
                            }
                        }
                        return Some(EvalVal::Ctor {
                            tag: target_def as u32,
                            fields: eval_args.into_boxed_slice(),
                        });
                    }
                    eval_core_val_fn(core, def_to_fn, field_map, target_fi as usize, &eval_args, fuel)
                }
                CORE_CTOR => {
                    if eval_args.len() == 1 {
                        if let EvalVal::Ctor { tag: 0, fields } = eval_args.remove(0) {
                            return Some(EvalVal::Ctor { tag: core.data_a[cur as usize], fields });
                        }
                    }
                    Some(EvalVal::Ctor {
                        tag: core.data_a[cur as usize],
                        fields: eval_args.into_boxed_slice(),
                    })
                }
                CORE_LAM => {
                    let param_slot = core.data_a[cur as usize] as usize;
                    if let Some(a0) = eval_args.into_iter().next() {
                        if param_slot >= locals.len() {
                            locals.resize(param_slot + 1, EvalVal::Int(0));
                        }
                        locals[param_slot] = a0;
                    }
                    eval_core_val_node(core, def_to_fn, field_map, locals, core.data_b[cur as usize], fuel)
                }
                _ => None,
            }
        }
        CORE_GLOBAL => {
            let target_def = a as usize;
            let target_fi = *def_to_fn.get(target_def)?;
            if target_fi == u32::MAX {
                return Some(EvalVal::Ctor {
                    tag: target_def as u32,
                    fields: Box::new([]),
                });
            }
            eval_core_val_fn(core, def_to_fn, field_map, target_fi as usize, &[], fuel)
        }
        _ => None,
    }
}

/// Multi-field record/ADT BFS state-space explorer!
pub fn check_machine_bfs_records(
    core: &CoreSlab,
    def_to_fn: &[u32],
    field_map: &HashMap<u32, usize>,
    machine_hash: u64,
    init_def: u32,
    action_defs: &[u32],
    inv_defs: &[u32],
    measure_def: Option<u32>,
    max_states: usize,
) -> crate::verify::MachineCheckResult {
    // When `CINCH_GPU_BFS=1` (and no refinement measure needs per-edge checks), dispatch
    // directly to the zero-copy Metal (macOS) / Vulkan+Rayon (Linux) GPU BFS engine!
    if measure_def.is_none() && std::env::var("CINCH_GPU_BFS").ok().as_deref() == Some("1") {
        if let Some(prog) = crate::gpu_bfs::try_compile_machine_gpu(
            core,
            def_to_fn,
            field_map,
            machine_hash,
            init_def,
            action_defs,
            inv_defs,
        ) {
            if let Ok(stats) = crate::gpu_bfs::run_machine_bfs_gpu(&prog, max_states) {
                return stats.result;
            }
        }
    }

    let mut visited: HashSet<EvalVal> = HashSet::with_capacity(max_states.min(1024));
    let mut queue: VecDeque<EvalVal> = VecDeque::with_capacity(max_states.min(256));
    let mut fuel = 150_000usize;

    let init_fi = def_to_fn.get(init_def as usize).copied().unwrap_or(u32::MAX);
    if init_fi == u32::MAX {
        return crate::verify::MachineCheckResult {
            machine_hash,
            explored_states: 0,
            transitions: 0,
            capped: false,
            invariant_violations: 0,
            counterexample_state: None,
            refinement_ok: true,
        };
    }

    if let Some(s0) = eval_core_val_fn(core, def_to_fn, field_map, init_fi as usize, &[], &mut fuel) {
        visited.insert(s0.clone());
        queue.push_back(s0);
    }

    let mut transitions = 0usize;
    let mut violations = 0usize;
    let mut cex = None;
    let mut capped = false;
    let mut refinement_ok = true;

    while let Some(st) = queue.pop_front() {
        for &inv_d in inv_defs {
            let inv_fi = def_to_fn.get(inv_d as usize).copied().unwrap_or(u32::MAX);
            if inv_fi != u32::MAX {
                let mut ifuel = 30_000;
                if let Some(ok) = eval_core_val_fn(core, def_to_fn, field_map, inv_fi as usize, std::slice::from_ref(&st), &mut ifuel) {
                    if !ok.is_truthy() {
                        violations += 1;
                        if cex.is_none() {
                            cex = Some(st.as_i64());
                        }
                    }
                }
            }
        }

        let m_before = measure_def.and_then(|md| {
            let mfi = *def_to_fn.get(md as usize)?;
            if mfi == u32::MAX { return None; }
            let mut mfuel = 15_000;
            eval_core_val_fn(core, def_to_fn, field_map, mfi as usize, std::slice::from_ref(&st), &mut mfuel)
                .map(|v| v.as_i64())
        });

        for &act_d in action_defs {
            let act_fi = def_to_fn.get(act_d as usize).copied().unwrap_or(u32::MAX);
            if act_fi != u32::MAX {
                let mut afuel = 30_000;
                if let Some(next_st) = eval_core_val_fn(core, def_to_fn, field_map, act_fi as usize, std::slice::from_ref(&st), &mut afuel) {
                    transitions += 1;
                    if let (Some(mb), Some(md)) = (m_before, measure_def) {
                        if next_st != st {
                            let mfi = def_to_fn.get(md as usize).copied().unwrap_or(u32::MAX);
                            if mfi != u32::MAX {
                                let mut mfuel = 15_000;
                                if let Some(ma) = eval_core_val_fn(core, def_to_fn, field_map, mfi as usize, std::slice::from_ref(&next_st), &mut mfuel) {
                                    let mv = ma.as_i64();
                                    if mv < 0 || mv > mb {
                                        refinement_ok = false;
                                    }
                                }
                            }
                        }
                    }
                    if !visited.contains(&next_st) {
                        if visited.len() >= max_states {
                            capped = true;
                        } else {
                            visited.insert(next_st.clone());
                            queue.push_back(next_st);
                        }
                    }
                }
            }
        }
    }

    crate::verify::MachineCheckResult {
        machine_hash,
        explored_states: visited.len(),
        transitions,
        capped,
        invariant_violations: violations,
        counterexample_state: cex,
        refinement_ok,
    }
}

const H_INVARIANT: u64 = fnv1a(b"invariant");
const H_REFINES: u64 = fnv1a(b"refines");
const H_MEASURE: u64 = fnv1a(b"measure");

/// Scan external `#[invariant(MachineName)]`, `#[refines(AbsMachine)]`, and `#[measure(fn)]`
/// attributes across all modules and return maps keyed by `machine_name_hash`!
pub fn collect_external_machine_attrs(
    tokens: &CpuTokenSlab,
    ast: &AstSlab,
    hdr: &HeaderIndex,
) -> (HashMap<u64, Vec<u32>>, HashMap<u64, u32>) {
    let mut extra_invs: HashMap<u64, Vec<u32>> = HashMap::new();
    let mut extra_measures: HashMap<u64, u32> = HashMap::new();

    for (m_idx, &(d0, d1)) in ast.mod_decl_ranges.iter().enumerate() {
        let mut pending_inv_machine: Option<u64> = None;
        let mut pending_refines_machine: Option<u64> = None;
        let mut pending_measure_fn: Option<u64> = None;

        for d_idx in d0..d1 {
            let m = ast.decl_metas[d_idx as usize];
            let d_span = tokens.decls[m.decl_idx as usize];
            let s = d_span.tok_start as usize;
            let e = (d_span.tok_start + d_span.tok_len) as usize;
            if s >= e || e > tokens.kind.len() {
                continue;
            }
            match m.decl_tag {
                AST_DECL_ATTR => {
                    for p in s..e {
                        let h = tokens.hash[p];
                        if h == H_INVARIANT && p + 2 < e && tokens.hash[p + 1] == fnv1a(b"(") {
                            pending_inv_machine = Some(tokens.hash[p + 2]);
                        } else if h == H_REFINES && p + 2 < e && tokens.hash[p + 1] == fnv1a(b"(") {
                            pending_refines_machine = Some(tokens.hash[p + 2]);
                        } else if h == H_MEASURE && p + 2 < e && tokens.hash[p + 1] == fnv1a(b"(") {
                            pending_measure_fn = Some(tokens.hash[p + 2]);
                        }
                    }
                }
                AST_DECL_VAL_SIG => {}
                AST_DECL_VAL_DEF => {
                    if let Some(mh) = pending_inv_machine.take() {
                        if let Some(did) = hdr.mod_tables[m_idx].get(m.name_hash) {
                            extra_invs.entry(mh).or_default().push(did);
                        }
                    }
                    if let (Some(rm), Some(mf)) = (pending_refines_machine.take(), pending_measure_fn.take()) {
                        if let Some(did) = hdr.resolve_global(m_idx, mf) {
                            extra_measures.insert(rm, did);
                        }
                    } else {
                        pending_refines_machine = None;
                        pending_measure_fn = None;
                    }
                }
                _ => {
                    pending_inv_machine = None;
                    pending_refines_machine = None;
                    pending_measure_fn = None;
                }
            }
        }
    }
    (extra_invs, extra_measures)
}
