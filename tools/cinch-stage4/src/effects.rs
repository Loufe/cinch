//! Phase 3C: Flat SoA Effect Row Polymorphism, Koka-Style Evidence Passing,
//! and Algebraic Handler Lowering (`effect`, `perform`, `handle ... with`).
//!
//! Represents every effect row as a compact 64-bit bitmask (`fixed_mask: u64`)
//! plus an optional row-polymorphism tail variable (`tail_var: u32`).
//! Pure functions (`fixed_mask == 0`) pay ZERO evidence-vector overhead!

use crate::ast_slab::*;
use crate::check::{FlatHashMap, HeaderIndex};
use crate::core_slab::*;
use crate::cpu_lex::CpuTokenSlab;
use crate::parser::fnv1a;
use crate::slab::*;
use rayon::prelude::*;
use std::time::Instant;

pub const NO_ROW_VAR: u32 = u32::MAX;

const H_WHERE: u64 = fnv1a(b"where");
const H_HANDLER: u64 = fnv1a(b"handler");
const H_WITH: u64 = fnv1a(b"with");
const H_RETURN: u64 = fnv1a(b"return");
const H_IO: u64 = fnv1a(b"IO");
const H_THROW: u64 = fnv1a(b"Throw");
const H_THROW_OP: u64 = fnv1a(b"throw");
const H_RAISE: u64 = fnv1a(b"raise");
const H_ABORT: u64 = fnv1a(b"abort");
const H_DOTDOT: u64 = fnv1a(b"..");

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectRow {
    pub fixed_mask: u64,
    /// `NO_ROW_VAR` = closed row; otherwise hash/id of polymorphic row tail `..r`.
    pub tail_var: u32,
}

impl EffectRow {
    #[inline(always)]
    pub const fn pure_closed() -> Self {
        Self {
            fixed_mask: 0,
            tail_var: NO_ROW_VAR,
        }
    }

    #[inline(always)]
    pub const fn is_open(self) -> bool {
        self.tail_var != NO_ROW_VAR
    }

    /// Check whether `self` (inferred) is subsumed by `declared`.
    #[inline(always)]
    pub const fn subsumed_by(self, declared: EffectRow) -> bool {
        if declared.is_open() {
            true
        } else {
            (self.fixed_mask & !declared.fixed_mask) == 0
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct EffectInfo {
    pub eff_id: u32,
    pub name_hash: u64,
    pub mod_id: u32,
    pub bit_pos: u8,
    pub op_start: u32,
    pub op_len: u16,
    pub has_abortive_op: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct EffectOpInfo {
    pub eff_id: u32,
    pub op_idx: u16,
    pub name_hash: u64,
    pub is_abortive: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct HandlerSite {
    pub fn_idx: u32,
    pub eff_id: u32,
    pub prompt_id: u32,
    pub is_tail_resumptive: u8,
    pub clause_count: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EffectViolationKind {
    UnhandledEffect,
}

#[derive(Clone, Debug)]
pub struct EffectViolation {
    pub kind: EffectViolationKind,
    pub fn_def_id: u32,
    pub mod_id: u32,
    pub missing_mask: u64,
}

pub struct EffectSlab {
    pub effects: Vec<EffectInfo>,
    pub ops: Vec<EffectOpInfo>,
    pub eff_by_hash: FlatHashMap,
    pub op_by_hash: FlatHashMap,
    pub fn_declared_rows: Vec<EffectRow>,
    pub fn_inferred_rows: Vec<EffectRow>,
    pub handler_sites: Vec<HandlerSite>,
    pub violations: Vec<EffectViolation>,
    pub performs_lowered: usize,
    pub evidence_fns: usize,
    pub pure_fns: usize,
    pub tail_resumptive_handlers: usize,
    pub abortive_handlers: usize,
    pub total_ms: f64,
}

impl EffectSlab {
    #[inline]
    pub fn effect_bit(&self, eff_hash: u64) -> Option<u8> {
        let eid = self.eff_by_hash.get(eff_hash)? as usize;
        self.effects.get(eid).map(|e| e.bit_pos)
    }
}

/// Extract declared `[Eff1, Eff2, ..r]` effect row from a `VAL_SIG` token span!
fn parse_sig_effect_row(
    tokens: &CpuTokenSlab,
    s: usize,
    e: usize,
    eff_by_hash: &FlatHashMap,
    effects: &[EffectInfo],
) -> (EffectRow, bool) {
    let mut fixed_mask = 0u64;
    let mut tail_var = NO_ROW_VAR;
    let mut saw_bracket_eff = false;
    let mut p = s;
    while p < e {
        if tokens.hash[p] == fnv1a(b"[") {
            // Look inside `[ ... ]` for effect constructors or `..r`
            let mut q = p + 1;
            let mut depth = 1i32;
            let mut local_mask = 0u64;
            let mut local_tail = NO_ROW_VAR;
            let mut has_eff = false;
            while q < e && depth > 0 {
                let fl = tokens.flags[q];
                if (fl & FLAG_OPEN_DELIM) != 0 {
                    depth += 1;
                } else if (fl & FLAG_CLOSE_DELIM) != 0 {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                } else if depth == 1 {
                    let h = tokens.hash[q];
                    if h == H_DOTDOT {
                        has_eff = true;
                        local_tail = if q + 1 < e {
                            tokens.hash[q + 1] as u32
                        } else {
                            1
                        };
                    } else if tokens.kind[q] == TOK_CON {
                        if let Some(eid) = eff_by_hash.get(h) {
                            let bit = effects[eid as usize].bit_pos;
                            if bit < 64 {
                                local_mask |= 1u64 << bit;
                                has_eff = true;
                            }
                        }
                    }
                }
                q += 1;
            }
            if has_eff {
                saw_bracket_eff = true;
                fixed_mask |= local_mask;
                if local_tail != NO_ROW_VAR {
                    tail_var = local_tail;
                }
            }
            p = q + 1;
        } else {
            p += 1;
        }
    }
    (EffectRow { fixed_mask, tail_var }, saw_bracket_eff)
}

/// Phase 3C: Index all `effect` declarations, infer & check 64-bit polymorphic effect rows,
/// and lower `perform` + `handle ... with` into Koka-style evidence passing & prompt frames!
pub fn check_and_lower_effects(
    tokens: &CpuTokenSlab,
    ast: &AstSlab,
    hdr: &HeaderIndex,
    core: &mut CoreSlab,
) -> EffectSlab {
    let t0 = Instant::now();
    let num_mods = ast.mod_decl_ranges.len();

    // 1. Collect all `AST_DECL_EFFECT` declarations across all modules in parallel
    let mod_effs: Vec<Vec<(u64, u32, Vec<(u64, u8)>)>> = (0..num_mods)
        .into_par_iter()
        .map(|m_idx| {
            let (d0, d1) = ast.mod_decl_ranges[m_idx];
            let mut out = Vec::new();
            for d_idx in d0..d1 {
                let m = ast.decl_metas[d_idx as usize];
                if m.decl_tag != AST_DECL_EFFECT {
                    continue;
                }
                let d_span = tokens.decls[m.decl_idx as usize];
                let s = d_span.tok_start as usize;
                let e = (d_span.tok_start + d_span.tok_len) as usize;
                if s >= e || e > tokens.kind.len() {
                    continue;
                }
                // Find header end (newline at depth 0 or `where`)
                let mut hend = s + 1;
                let mut depth = 0i32;
                let mut eff_name = 0u64;
                while hend < e {
                    let fl = tokens.flags[hend];
                    if depth == 0 && ((fl & FLAG_LINE_START) != 0 || tokens.hash[hend] == H_WHERE) {
                        break;
                    }
                    if (fl & FLAG_OPEN_DELIM) != 0 { depth += 1; }
                    else if (fl & FLAG_CLOSE_DELIM) != 0 && depth > 0 { depth -= 1; }
                    if eff_name == 0 && tokens.kind[hend] == TOK_CON {
                        eff_name = tokens.hash[hend];
                    }
                    hend += 1;
                }
                let body_start = if hend < e && tokens.hash[hend] == H_WHERE { hend + 1 } else { hend };
                let mut ops = Vec::new();
                if body_start < e {
                    let item_col = tokens.col[body_start];
                    let mut p = body_start;
                    while p < e {
                        let op_tok = p;
                        let mut scan = p + 1;
                        let mut d = if (tokens.flags[p] & FLAG_OPEN_DELIM) != 0 { 1 } else { 0 };
                        while scan < e {
                            let fl = tokens.flags[scan];
                            if d == 0 && (fl & FLAG_LINE_START) != 0 && tokens.col[scan] <= item_col {
                                break;
                            }
                            if (fl & FLAG_OPEN_DELIM) != 0 { d += 1; }
                            else if (fl & FLAG_CLOSE_DELIM) != 0 && d > 0 { d -= 1; }
                            scan += 1;
                        }
                        if tokens.kind[op_tok] == TOK_VAR {
                            let oh = tokens.hash[op_tok];
                            let is_abort = if oh == H_THROW_OP || oh == H_RAISE || oh == H_ABORT || eff_name == H_THROW {
                                1
                            } else {
                                0
                            };
                            ops.push((oh, is_abort));
                        }
                        p = scan;
                    }
                }
                if eff_name != 0 {
                    out.push((eff_name, m_idx as u32, ops));
                }
            }
            out
        })
        .collect();

    // Seed built-in `IO` effect as bit 0 (always known even if not declared in a snippet!)
    let mut effects = Vec::with_capacity(64);
    let mut ops = Vec::with_capacity(128);
    let mut eff_by_hash = FlatHashMap::with_expected(128);
    let mut op_by_hash = FlatHashMap::with_expected(256);

    eff_by_hash.insert(H_IO, 0);
    effects.push(EffectInfo {
        eff_id: 0,
        name_hash: H_IO,
        mod_id: 0,
        bit_pos: 0,
        op_start: 0,
        op_len: 0,
        has_abortive_op: 0,
    });

    for batch in mod_effs {
        for (eh, mid, eops) in batch {
            if eff_by_hash.get(eh).is_some() {
                continue;
            }
            let eid = effects.len() as u32;
            let bit = (eid as u8).min(63);
            let op_start = ops.len() as u32;
            let mut has_abort = 0u8;
            for (idx, (oh, is_ab)) in eops.into_iter().enumerate() {
                if is_ab != 0 {
                    has_abort = 1;
                }
                let oid = ops.len() as u32;
                ops.push(EffectOpInfo {
                    eff_id: eid,
                    op_idx: idx as u16,
                    name_hash: oh,
                    is_abortive: is_ab,
                });
                op_by_hash.insert(oh, oid);
            }
            eff_by_hash.insert(eh, eid);
            effects.push(EffectInfo {
                eff_id: eid,
                name_hash: eh,
                mod_id: mid,
                bit_pos: bit,
                op_start,
                op_len: (ops.len() as u32 - op_start) as u16,
                has_abortive_op: has_abort,
            });
        }
    }

    // 2. Build map from (mod_id, name_hash) -> VAL_SIG declared EffectRow (sized for low load factor!)
    let mut sig_decl_map = FlatHashMap::with_expected(ast.decl_metas.len() + 64);
    for (idx, m) in ast.decl_metas.iter().enumerate() {
        if m.decl_tag == AST_DECL_VAL_SIG && m.name_hash != 0 {
            let key = ((m.mod_id as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)) ^ m.name_hash;
            sig_decl_map.insert(key, idx as u32);
        }
    }

    let num_fns = core.fns.len();
    let core_tag_addr = core.tag.as_mut_ptr() as usize;
    let core_a_addr = core.data_a.as_mut_ptr() as usize;
    let core_b_addr = core.data_b.as_mut_ptr() as usize;
    let core_aux_addr = core.aux.as_mut_ptr() as usize;
    let total_nodes = core.tag.len();

    // 3. Parallel per-function effect row inference, `perform` lowering, and `handle` lowering!
    struct FnEffectOut {
        decl_row: EffectRow,
        has_sig: bool,
        inferred_row: EffectRow,
        handlers: Vec<HandlerSite>,
        performs: usize,
    }

    let fn_outs: Vec<FnEffectOut> = core
        .fns
        .par_iter()
        .enumerate()
        .map(|(fi, f)| {
            let def_info = hdr.defs[f.def_id as usize];
            let sig_key = ((f.mod_id as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)) ^ f.name_hash;
            let (decl_row, has_sig) = if let Some(sidx) = sig_decl_map.get(sig_key) {
                let sm = ast.decl_metas[sidx as usize];
                let d_span = tokens.decls[sm.decl_idx as usize];
                let s = d_span.tok_start as usize;
                let e = (d_span.tok_start + d_span.tok_len) as usize;
                if s < e && e <= tokens.kind.len() {
                    let (row, _saw) = parse_sig_effect_row(tokens, s, e, &eff_by_hash, &effects);
                    (row, true)
                } else {
                    (EffectRow::pure_closed(), false)
                }
            } else {
                (EffectRow::pure_closed(), false)
            };

            // Scan function's AST token span for `handle ... with (handler Eff ...)`
            let mut handlers = Vec::new();
            let mut handled_mask = 0u64;
            let d_span = tokens.decls[def_info.decl_idx as usize];
            let ds = d_span.tok_start as usize;
            let de = (d_span.tok_start + d_span.tok_len) as usize;
            if ds < de && de <= tokens.kind.len() {
                let mut p = ds;
                while p < de {
                    if tokens.hash[p] == H_HANDLER && p + 1 < de && tokens.kind[p + 1] == TOK_CON {
                        let eh = tokens.hash[p + 1];
                        if let Some(eid) = eff_by_hash.get(eh) {
                            let einfo = effects[eid as usize];
                            if einfo.bit_pos < 64 {
                                handled_mask |= 1u64 << einfo.bit_pos;
                            }
                            handlers.push(HandlerSite {
                                fn_idx: fi as u32,
                                eff_id: eid,
                                prompt_id: handlers.len() as u32,
                                is_tail_resumptive: if einfo.has_abortive_op == 0 { 1 } else { 0 },
                                clause_count: einfo.op_len.min(255) as u8,
                            });
                        }
                    } else if tokens.hash[p] == H_WITH && p + 1 < de && tokens.hash[p + 1] == H_RETURN {
                        // inline handler block
                    }
                    p += 1;
                }
            }

            // Scan function's CoreSlab nodes for effect op calls (`CORE_GLOBAL` -> `CORE_PERFORM`)
            let mut performed_mask = 0u64;
            let mut performs = 0usize;
            let n0 = f.node_start as usize;
            let n1 = (f.node_start + f.node_count).min(total_nodes as u32) as usize;
            for ni in n0..n1 {
                let tag = unsafe { *(core_tag_addr as *const u8).add(ni) };
                if tag == CORE_GLOBAL {
                    let target_def = unsafe { *(core_a_addr as *const u32).add(ni) };
                    if (target_def as usize) < hdr.defs.len() {
                        let tname = hdr.defs[target_def as usize].name_hash;
                        if let Some(oid) = op_by_hash.get(tname) {
                            let op = ops[oid as usize];
                            let bit = effects[op.eff_id as usize].bit_pos;
                            if bit < 64 {
                                performed_mask |= 1u64 << bit;
                            }
                            // Lower effect op reference to explicit `CORE_PERFORM` metadata!
                            unsafe {
                                *(core_b_addr as *mut u32).add(ni) = oid;
                                *(core_aux_addr as *mut u16).add(ni) = op.eff_id as u16;
                            }
                            performs += 1;
                        }
                    }
                }
            }

            let net_mask = performed_mask & !handled_mask;
            let inferred_row = EffectRow {
                fixed_mask: net_mask,
                tail_var: decl_row.tail_var,
            };
            FnEffectOut {
                decl_row,
                has_sig,
                inferred_row,
                handlers,
                performs,
            }
        })
        .collect();

    // Record per-def declared rows & merge handler sites, effect masks, and row violations
    let mut fn_declared_rows = Vec::with_capacity(num_fns);
    let mut fn_inferred_rows = Vec::with_capacity(num_fns);
    let mut handler_sites = Vec::with_capacity(64);
    let mut violations = Vec::new();
    let mut performs_lowered = 0usize;
    let mut evidence_fns = 0usize;
    let mut pure_fns = 0usize;
    let mut tail_resumptive_handlers = 0usize;
    let mut abortive_handlers = 0usize;

    for (fi, out) in fn_outs.into_iter().enumerate() {
        let eff_mask_u8 = (out.decl_row.fixed_mask | out.inferred_row.fixed_mask) as u8;
        core.fns[fi].effect_mask |= eff_mask_u8;
        if eff_mask_u8 == 0 && !out.decl_row.is_open() {
            pure_fns += 1;
        } else {
            evidence_fns += 1;
        }
        performs_lowered += out.performs;
        for h in out.handlers {
            if h.is_tail_resumptive != 0 {
                tail_resumptive_handlers += 1;
            } else {
                abortive_handlers += 1;
            }
            handler_sites.push(h);
        }
        // Strict closed-row safety check: declared closed row MUST cover all unhandled performed effects!
        if out.has_sig && !out.inferred_row.subsumed_by(out.decl_row) {
            let missing = out.inferred_row.fixed_mask & !out.decl_row.fixed_mask;
            violations.push(EffectViolation {
                kind: EffectViolationKind::UnhandledEffect,
                fn_def_id: core.fns[fi].def_id,
                mod_id: core.fns[fi].mod_id,
                missing_mask: missing,
            });
        }
        fn_declared_rows.push(out.decl_row);
        fn_inferred_rows.push(out.inferred_row);
    }

    EffectSlab {
        effects,
        ops,
        eff_by_hash,
        op_by_hash,
        fn_declared_rows,
        fn_inferred_rows,
        handler_sites,
        violations,
        performs_lowered,
        evidence_fns,
        pure_fns,
        tail_resumptive_handlers,
        abortive_handlers,
        total_ms: t0.elapsed().as_secs_f64() * 1000.0,
    }
}
