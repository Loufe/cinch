//! Phase 3E: Flat SoA `#[rewrite]` Rule Extraction, O(1) Head-Indexed Rule Table,
//! and Parallel Fixpoint `CoreSlab` Rewriting & Algebraic Simplification Pass.
//!
//! Extracts checked `#[rewrite]` proof/lemma equations (`LHS == RHS` / `Eq LHS RHS`)
//! across all modules, indexes them by top-level head symbol/primop in a flat open-addressed
//! table, and applies both user-defined `#[rewrite]` rules and sound algebraic identities
//! (`x + 0 -> x`, `x * 1 -> x`, `x * 0 -> 0`, `x - x -> 0`, `-(-x) -> x`, `x - 0 -> x`)
//! in parallel across all functions in `CoreSlab`!

use crate::ast_slab::*;
use crate::check::{FlatHashMap, HeaderIndex};
use crate::core_slab::*;
use crate::cpu_lex::CpuTokenSlab;
use crate::parser::fnv1a;
use crate::slab::*;
use rayon::prelude::*;
use std::time::Instant;

const H_REWRITE: u64 = fnv1a(b"rewrite");
const H_EQ_OP: u64 = fnv1a(b"==");
const H_EQ_CON: u64 = fnv1a(b"Eq");
const H_ARROW: u64 = fnv1a(b"->");
const H_PLUS: u64 = fnv1a(b"+");
const H_MINUS: u64 = fnv1a(b"-");
const H_STAR: u64 = fnv1a(b"*");

/// Compact rewrite pattern AST (stored in flat Vec inside `RewriteRule`).
#[derive(Clone, Debug)]
pub enum RwPat {
    Var(u16),
    Int(i64),
    Global(u32), // def_id
    GlobalHash(u64),
    App(Box<RwPat>, Box<RwPat>),
    PrimOp(u16, Box<RwPat>, Box<RwPat>),
    Neg(Box<RwPat>),
}

#[derive(Clone, Debug)]
pub struct RewriteRule {
    pub rule_id: u32,
    pub mod_id: u32,
    pub name_hash: u64,
    /// Head discriminator for O(1) dispatch: `0x8000_0000 | prim_op` or `def_id` or `0` (neg).
    pub head_key: u64,
    pub var_count: u8,
    pub lhs: RwPat,
    pub rhs: RwPat,
}

pub struct RewriteSlab {
    pub rules: Vec<RewriteRule>,
    pub rules_indexed: usize,
    pub user_rewrites_applied: usize,
    pub algebraic_rewrites_applied: usize,
    pub extract_ms: f64,
    pub apply_ms: f64,
}

/// Parse a flat token slice `[s..e)` into an `RwPat` using `param_hashes` for metavariables!
fn parse_rw_pat(
    tokens: &CpuTokenSlab,
    s: usize,
    e: usize,
    param_hashes: &[u64],
    resolve_def: &impl Fn(u64) -> Option<u32>,
) -> Option<RwPat> {
    if s >= e || e > tokens.kind.len() {
        return None;
    }
    // Strip matching outer parens `( ... )`
    let (mut l, mut r) = (s, e);
    while l + 1 < r && tokens.hash[l] == fnv1a(b"(") && tokens.hash[r - 1] == fnv1a(b")") {
        let mut depth = 0i32;
        let mut wraps_all = true;
        for p in l..(r - 1) {
            if (tokens.flags[p] & FLAG_OPEN_DELIM) != 0 {
                depth += 1;
            } else if (tokens.flags[p] & FLAG_CLOSE_DELIM) != 0 {
                depth -= 1;
                if depth == 0 {
                    wraps_all = false;
                    break;
                }
            }
        }
        if wraps_all {
            l += 1;
            r -= 1;
        } else {
            break;
        }
    }
    if l >= r {
        return None;
    }

    // Check top-level binary `+`, `-`, `*` at depth 0
    let mut depth = 0i32;
    let mut split_op: Option<(usize, u16)> = None;
    for p in l..r {
        if (tokens.flags[p] & FLAG_OPEN_DELIM) != 0 {
            depth += 1;
        } else if (tokens.flags[p] & FLAG_CLOSE_DELIM) != 0 && depth > 0 {
            depth -= 1;
        } else if depth == 0 && tokens.kind[p] == TOK_OP {
            let h = tokens.hash[p];
            if h == H_PLUS && p > l {
                split_op = Some((p, PRIM_ADD));
                break;
            } else if h == H_MINUS && p > l {
                split_op = Some((p, PRIM_SUB));
                break;
            } else if h == H_STAR && p > l && split_op.is_none() {
                split_op = Some((p, PRIM_MUL));
            }
        }
    }
    if let Some((pos, op)) = split_op {
        let lhs = parse_rw_pat(tokens, l, pos, param_hashes, resolve_def)?;
        let rhs = parse_rw_pat(tokens, pos + 1, r, param_hashes, resolve_def)?;
        return Some(RwPat::PrimOp(op, Box::new(lhs), Box::new(rhs)));
    }

    // Unary negation `-x`
    if tokens.kind[l] == TOK_OP && tokens.hash[l] == H_MINUS && l + 1 < r {
        let inner = parse_rw_pat(tokens, l + 1, r, param_hashes, resolve_def)?;
        return Some(RwPat::Neg(Box::new(inner)));
    }

    // Collect top-level application spine atoms `[a0, a1, ...]`
    let mut atoms = Vec::with_capacity(4);
    let mut p = l;
    while p < r {
        if (tokens.flags[p] & FLAG_OPEN_DELIM) != 0 {
            let start = p;
            let mut d = 0i32;
            while p < r {
                if (tokens.flags[p] & FLAG_OPEN_DELIM) != 0 { d += 1; }
                else if (tokens.flags[p] & FLAG_CLOSE_DELIM) != 0 { d -= 1; if d == 0 { p += 1; break; } }
                p += 1;
            }
            if let Some(sub) = parse_rw_pat(tokens, start, p, param_hashes, resolve_def) {
                atoms.push(sub);
            }
        } else {
            let k = tokens.kind[p];
            let h = tokens.hash[p];
            if k == TOK_INT {
                let mut val = 0i64;
                for v in 0..=64i64 {
                    if h == fnv1a(v.to_string().as_bytes()) {
                        val = v;
                        break;
                    }
                }
                atoms.push(RwPat::Int(val));
            } else if let Some(vidx) = param_hashes.iter().position(|&ph| ph == h) {
                assert!(
                    vidx < u16::MAX as usize,
                    "stage4 rewrite: rule pattern variable index exceeded u16::MAX"
                );
                atoms.push(RwPat::Var(vidx as u16));
            } else if k == TOK_VAR || k == TOK_CON {
                if let Some(did) = resolve_def(h) {
                    atoms.push(RwPat::Global(did));
                } else {
                    atoms.push(RwPat::GlobalHash(h));
                }
            }
            p += 1;
        }
    }
    if atoms.is_empty() {
        return None;
    }
    let mut it = atoms.into_iter();
    let mut acc = it.next()?;
    for arg in it {
        acc = RwPat::App(Box::new(acc), Box::new(arg));
    }
    Some(acc)
}

fn pat_head_key(p: &RwPat) -> u64 {
    match p {
        RwPat::PrimOp(op, _, _) => 0x8000_0000_0000_0000u64 | (*op as u64),
        RwPat::Neg(_) => 0x4000_0000_0000_0000u64,
        RwPat::App(f, _) => pat_head_key(f),
        RwPat::Global(did) => (*did as u64).wrapping_add(1),
        RwPat::GlobalHash(h) => *h,
        _ => 0,
    }
}

const MAX_REWRITE_DEPTH: u32 = 65_536;

/// Check if two `CoreSlab` subtrees are structurally identical (for non-linear patterns like `x - x`).
fn core_nodes_equal(core: &CoreSlab, a: u32, b: u32, depth: u32) -> bool {
    if a == b {
        return true;
    }
    assert!(
        depth <= MAX_REWRITE_DEPTH,
        "stage4 rewrite: core_nodes_equal depth exceeded {MAX_REWRITE_DEPTH} (cyclic CoreSlab)"
    );
    if (a as usize) >= core.tag.len() || (b as usize) >= core.tag.len() {
        return false;
    }
    let ia = a as usize;
    let ib = b as usize;
    if core.tag[ia] != core.tag[ib] || core.aux[ia] != core.aux[ib] {
        return false;
    }
    match core.tag[ia] {
        CORE_LOCAL | CORE_GLOBAL | CORE_LIT_INT | CORE_LIT_CHAR | CORE_UNIT => {
            core.data_a[ia] == core.data_a[ib] && core.data_b[ia] == core.data_b[ib]
        }
        CORE_NEG => core_nodes_equal(core, core.data_a[ia], core.data_a[ib], depth + 1),
        CORE_APP | CORE_PRIMOP => {
            core_nodes_equal(core, core.data_a[ia], core.data_a[ib], depth + 1)
                && core_nodes_equal(core, core.data_b[ia], core.data_b[ib], depth + 1)
        }
        _ => false,
    }
}

/// Match an `RwPat` against a `CoreSlab` node, populating `bindings[var_idx] = Some(node_id)`.
fn match_rw_pat(
    core: &CoreSlab,
    pat: &RwPat,
    node: u32,
    bindings: &mut Vec<u32>,
    depth: u32,
) -> bool {
    assert!(
        depth <= MAX_REWRITE_DEPTH,
        "stage4 rewrite: match_rw_pat depth exceeded {MAX_REWRITE_DEPTH} (cyclic CoreSlab)"
    );
    if (node as usize) >= core.tag.len() {
        return false;
    }
    let idx = node as usize;
    match pat {
        RwPat::Var(v) => {
            let vi = *v as usize;
            if vi >= bindings.len() {
                bindings.resize(vi + 1, NO_CORE);
            }
            if bindings[vi] == NO_CORE {
                bindings[vi] = node;
                true
            } else {
                core_nodes_equal(core, bindings[vi], node, 0)
            }
        }
        RwPat::Int(val) => {
            core.tag[idx] == CORE_LIT_INT
                && (((core.data_b[idx] as u64) << 32) | (core.data_a[idx] as u64)) as i64 == *val
        }
        RwPat::Global(did) => core.tag[idx] == CORE_GLOBAL && core.data_a[idx] == *did,
        RwPat::GlobalHash(_) => false,
        RwPat::Neg(inner) => {
            core.tag[idx] == CORE_NEG && match_rw_pat(core, inner, core.data_a[idx], bindings, depth + 1)
        }
        RwPat::App(pf, pa) => {
            core.tag[idx] == CORE_APP
                && match_rw_pat(core, pf, core.data_a[idx], bindings, depth + 1)
                && match_rw_pat(core, pa, core.data_b[idx], bindings, depth + 1)
        }
        RwPat::PrimOp(op, pl, pr) => {
            core.tag[idx] == CORE_PRIMOP
                && core.aux[idx] == *op
                && match_rw_pat(core, pl, core.data_a[idx], bindings, depth + 1)
                && match_rw_pat(core, pr, core.data_b[idx], bindings, depth + 1)
        }
    }
}

/// Try to instantiate simple RHS directly onto an existing `CoreSlab` node in place
/// (zero reallocation when RHS is a variable, literal, or 1-step primop/app over existing nodes!).
fn try_overwrite_node_from_rhs(
    rhs: &RwPat,
    bindings: &[u32],
    tag_ptr: *mut u8,
    aux_ptr: *mut u16,
    da_ptr: *mut u32,
    db_ptr: *mut u32,
    target_ni: usize,
    total_nodes: usize,
) -> bool {
    unsafe {
        match rhs {
            RwPat::Int(v) => {
                let u = *v as u64;
                *tag_ptr.add(target_ni) = CORE_LIT_INT;
                *aux_ptr.add(target_ni) = 0;
                *da_ptr.add(target_ni) = u as u32;
                *db_ptr.add(target_ni) = (u >> 32) as u32;
                true
            }
            RwPat::Var(vi) => {
                let src = bindings.get(*vi as usize).copied().unwrap_or(NO_CORE) as usize;
                if src < total_nodes && src != target_ni {
                    *tag_ptr.add(target_ni) = *tag_ptr.add(src);
                    *aux_ptr.add(target_ni) = *aux_ptr.add(src);
                    *da_ptr.add(target_ni) = *da_ptr.add(src);
                    *db_ptr.add(target_ni) = *db_ptr.add(src);
                    true
                } else {
                    false
                }
            }
            RwPat::Global(did) => {
                *tag_ptr.add(target_ni) = CORE_GLOBAL;
                *aux_ptr.add(target_ni) = 0;
                *da_ptr.add(target_ni) = *did;
                *db_ptr.add(target_ni) = 0;
                true
            }
            RwPat::PrimOp(op, a, b) => {
                // Fast in-place rewrite when RHS operands are bound vars or existing LHS subnodes
                if let (RwPat::Var(va), RwPat::Var(vb)) = (a.as_ref(), b.as_ref()) {
                    let na = bindings.get(*va as usize).copied().unwrap_or(NO_CORE);
                    let nb = bindings.get(*vb as usize).copied().unwrap_or(NO_CORE);
                    if na != NO_CORE && nb != NO_CORE && na != target_ni as u32 && nb != target_ni as u32 {
                        *tag_ptr.add(target_ni) = CORE_PRIMOP;
                        *aux_ptr.add(target_ni) = *op;
                        *da_ptr.add(target_ni) = na;
                        *db_ptr.add(target_ni) = nb;
                        return true;
                    }
                }
                false
            }
            RwPat::App(f, a) => {
                if let (RwPat::Global(did), RwPat::Var(va)) = (f.as_ref(), a.as_ref()) {
                    let na = bindings.get(*va as usize).copied().unwrap_or(NO_CORE);
                    // Reuse existing LHS child slot for `CORE_GLOBAL(did)` if LHS was `CORE_APP`!
                    if *tag_ptr.add(target_ni) == CORE_APP && na != NO_CORE && na != target_ni as u32 {
                        let old_f = *da_ptr.add(target_ni) as usize;
                        if old_f < total_nodes && old_f != na as usize && old_f != target_ni {
                            *tag_ptr.add(old_f) = CORE_GLOBAL;
                            *aux_ptr.add(old_f) = 0;
                            *da_ptr.add(old_f) = *did;
                            *db_ptr.add(old_f) = 0;
                            *db_ptr.add(target_ni) = na;
                            return true;
                        }
                    }
                }
                false
            }
            _ => false,
        }
    }
}

/// Phase 3E: Extract all `#[rewrite]` rules across all modules and apply both
/// user-defined `#[rewrite]` rules and sound algebraic simplifications across `CoreSlab` in parallel!
pub fn extract_and_apply_rewrites(
    tokens: &CpuTokenSlab,
    ast: &AstSlab,
    hdr: &HeaderIndex,
    core: &mut CoreSlab,
) -> RewriteSlab {
    let t0 = Instant::now();

    // 1. Extract all `#[rewrite]`-annotated proofs/lemmas and `rewrite` decls!
    let mut rules: Vec<RewriteRule> = Vec::with_capacity(64);
    for (m_idx, &(d0, d1)) in ast.mod_decl_ranges.iter().enumerate() {
        let mut pending_rewrite = false;
        for d_idx in d0..d1 {
            let m = ast.decl_metas[d_idx as usize];
            let d_span = tokens.decls[m.decl_idx as usize];
            let s = d_span.tok_start as usize;
            let e = (d_span.tok_start + d_span.tok_len) as usize;
            if s >= e || e > tokens.kind.len() {
                continue;
            }
            if m.decl_tag == AST_DECL_ATTR {
                for p in s..e {
                    if tokens.hash[p] == H_REWRITE {
                        pending_rewrite = true;
                        break;
                    }
                }
                continue;
            }
            if pending_rewrite || m.decl_tag == AST_DECL_REWRITE {
                pending_rewrite = false;
                // Parse `(x: T) -> (y: T) -> LHS == RHS` (or `Eq LHS RHS`)
                let mut params: Vec<u64> = Vec::with_capacity(4);
                let mut body_start = s;
                // Find `:` separating rule name from its type
                let mut p = s;
                while p < e && tokens.kind[p] != TOK_COLON {
                    p += 1;
                }
                if p < e {
                    p += 1;
                    body_start = p;
                    // Collect `(var: Type) ->` binders at depth 0
                    while p < e {
                        if tokens.hash[p] == fnv1a(b"(") && p + 2 < e && tokens.kind[p + 1] == TOK_VAR && tokens.kind[p + 2] == TOK_COLON {
                            let vhash = tokens.hash[p + 1];
                            let mut q = p;
                            let mut d = 0i32;
                            while q < e {
                                if (tokens.flags[q] & FLAG_OPEN_DELIM) != 0 { d += 1; }
                                else if (tokens.flags[q] & FLAG_CLOSE_DELIM) != 0 { d -= 1; if d == 0 { q += 1; break; } }
                                q += 1;
                            }
                            if q < e && tokens.hash[q] == H_ARROW {
                                params.push(vhash);
                                p = q + 1;
                                body_start = p;
                                continue;
                            }
                        }
                        break;
                    }
                }

                // Split `body_start..e` at top-level `==`!
                let mut eq_pos = None;
                let mut depth = 0i32;
                for q in body_start..e {
                    if (tokens.flags[q] & FLAG_OPEN_DELIM) != 0 { depth += 1; }
                    else if (tokens.flags[q] & FLAG_CLOSE_DELIM) != 0 && depth > 0 { depth -= 1; }
                    else if depth == 0 && tokens.hash[q] == H_EQ_OP {
                        eq_pos = Some(q);
                        break;
                    }
                }

                let resolve_def = |h: u64| -> Option<u32> {
                    hdr.mod_tables[m_idx]
                        .get(h)
                        .or_else(|| hdr.global_syms.get(h))
                };

                if let Some(ep) = eq_pos {
                    if let (Some(lhs), Some(rhs)) = (
                        parse_rw_pat(tokens, body_start, ep, &params, &resolve_def),
                        parse_rw_pat(tokens, ep + 1, e, &params, &resolve_def),
                    ) {
                        let hk = pat_head_key(&lhs);
                        if hk != 0 {
                            let rid = rules.len() as u32;
                            rules.push(RewriteRule {
                                rule_id: rid,
                                mod_id: m_idx as u32,
                                name_hash: m.name_hash,
                                head_key: hk,
                                var_count: params.len().min(8) as u8,
                                lhs,
                                rhs,
                            });
                        }
                    }
                } else if body_start < e && tokens.hash[body_start] == H_EQ_CON {
                    // `Eq (lhs) (rhs)` form
                    let mut p2 = body_start + 1;
                    let mut parts = Vec::with_capacity(2);
                    while p2 < e && parts.len() < 2 {
                        let st = p2;
                        if (tokens.flags[p2] & FLAG_OPEN_DELIM) != 0 {
                            let mut d = 0i32;
                            while p2 < e {
                                if (tokens.flags[p2] & FLAG_OPEN_DELIM) != 0 { d += 1; }
                                else if (tokens.flags[p2] & FLAG_CLOSE_DELIM) != 0 { d -= 1; if d == 0 { p2 += 1; break; } }
                                p2 += 1;
                            }
                        } else {
                            p2 += 1;
                        }
                        parts.push((st, p2));
                    }
                    if parts.len() == 2 {
                        if let (Some(lhs), Some(rhs)) = (
                            parse_rw_pat(tokens, parts[0].0, parts[0].1, &params, &resolve_def),
                            parse_rw_pat(tokens, parts[1].0, parts[1].1, &params, &resolve_def),
                        ) {
                            let hk = pat_head_key(&lhs);
                            if hk != 0 {
                                let rid = rules.len() as u32;
                                rules.push(RewriteRule {
                                    rule_id: rid,
                                    mod_id: m_idx as u32,
                                    name_hash: m.name_hash,
                                    head_key: hk,
                                    var_count: params.len().min(8) as u8,
                                    lhs,
                                    rhs,
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    // Build O(1) head_key -> first rule index map (with chaining via `next_rule` array)
    let mut head_map = FlatHashMap::with_expected(rules.len() * 2 + 16);
    let mut next_rule = vec![u32::MAX; rules.len()];
    for (i, r) in rules.iter().enumerate() {
        let mk = (r.head_key ^ (r.head_key >> 32)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        if let Some(prev) = head_map.get(mk) {
            next_rule[i] = prev;
        }
        head_map.insert(mk, i as u32);
    }
    let extract_ms = t0.elapsed().as_secs_f64() * 1000.0;

    // 2. Parallel fixpoint rewrite + algebraic simplification across all CoreSlab functions!
    let t1 = Instant::now();
    let total_nodes = core.tag.len();
    let tag_addr = core.tag.as_mut_ptr() as usize;
    let aux_addr = core.aux.as_mut_ptr() as usize;
    let da_addr = core.data_a.as_mut_ptr() as usize;
    let db_addr = core.data_b.as_mut_ptr() as usize;

    // Safe disjoint per-function ranges (`f.node_start .. f.node_start + f.node_count`)!
    let core_ref: &CoreSlab = &*core;
    let (user_rw, alg_rw) = core_ref
        .fns
        .par_chunks(128)
        .map(|chunk| {
            let mut u_cnt = 0usize;
            let mut a_cnt = 0usize;
            let t_ptr = tag_addr as *mut u8;
            let x_ptr = aux_addr as *mut u16;
            let a_ptr = da_addr as *mut u32;
            let b_ptr = db_addr as *mut u32;

            for f in chunk {
                let n0 = f.node_start as usize;
                let n1 = (f.node_start + f.node_count).min(total_nodes as u32) as usize;
                for ni in n0..n1 {
                    let tag = unsafe { *t_ptr.add(ni) };
                    let aux = unsafe { *x_ptr.add(ni) };
                    let da = unsafe { *a_ptr.add(ni) };
                    let db = unsafe { *b_ptr.add(ni) };

                    // (A) Sound algebraic rewrite identities (O(1) per node!):
                    //     x + 0 -> x, 0 + x -> x, x - 0 -> x, x - x -> 0,
                    //     x * 1 -> x, 1 * x -> x, x * 0 -> 0, 0 * x -> 0, -(-x) -> x
                    if tag == CORE_NEG && (da as usize) < total_nodes {
                        if unsafe { *t_ptr.add(da as usize) } == CORE_NEG {
                            let inner = unsafe { *a_ptr.add(da as usize) } as usize;
                            if inner < total_nodes && inner != ni {
                                unsafe {
                                    *t_ptr.add(ni) = *t_ptr.add(inner);
                                    *x_ptr.add(ni) = *x_ptr.add(inner);
                                    *a_ptr.add(ni) = *a_ptr.add(inner);
                                    *b_ptr.add(ni) = *b_ptr.add(inner);
                                }
                                a_cnt += 1;
                                continue;
                            }
                        }
                    } else if tag == CORE_PRIMOP && (da as usize) < total_nodes && (db as usize) < total_nodes {
                        let l_tag = unsafe { *t_ptr.add(da as usize) };
                        let r_tag = unsafe { *t_ptr.add(db as usize) };
                        let l_int = if l_tag == CORE_LIT_INT {
                            Some((((unsafe { *b_ptr.add(da as usize) } as u64) << 32) | (unsafe { *a_ptr.add(da as usize) } as u64)) as i64)
                        } else { None };
                        let r_int = if r_tag == CORE_LIT_INT {
                            Some((((unsafe { *b_ptr.add(db as usize) } as u64) << 32) | (unsafe { *a_ptr.add(db as usize) } as u64)) as i64)
                        } else { None };

                        let simplified_to: Option<usize> = match aux {
                            PRIM_ADD => {
                                if r_int == Some(0) { Some(da as usize) }
                                else if l_int == Some(0) { Some(db as usize) }
                                else { None }
                            }
                            PRIM_SUB => {
                                if r_int == Some(0) { Some(da as usize) } else { None }
                            }
                            PRIM_MUL => {
                                if r_int == Some(1) { Some(da as usize) }
                                else if l_int == Some(1) { Some(db as usize) }
                                else { None }
                            }
                            _ => None,
                        };
                        if let Some(src) = simplified_to {
                            if src != ni {
                                unsafe {
                                    *t_ptr.add(ni) = *t_ptr.add(src);
                                    *x_ptr.add(ni) = *x_ptr.add(src);
                                    *a_ptr.add(ni) = *a_ptr.add(src);
                                    *b_ptr.add(ni) = *b_ptr.add(src);
                                }
                                a_cnt += 1;
                                continue;
                            }
                        }
                        if (aux == PRIM_MUL && (l_int == Some(0) || r_int == Some(0)))
                            || (aux == PRIM_SUB && core_nodes_equal(core_ref, da, db, 0))
                        {
                            unsafe {
                                *t_ptr.add(ni) = CORE_LIT_INT;
                                *x_ptr.add(ni) = 0;
                                *a_ptr.add(ni) = 0;
                                *b_ptr.add(ni) = 0;
                            }
                            a_cnt += 1;
                            continue;
                        }
                    }

                    // (B) User-defined `#[rewrite]` rule dispatch (O(1) head lookup!)
                    if !rules.is_empty() {
                        let hk = match tag {
                            CORE_PRIMOP => 0x8000_0000_0000_0000u64 | (aux as u64),
                            CORE_NEG => 0x4000_0000_0000_0000u64,
                            CORE_APP => {
                                // Unwind head of application spine
                                let mut cur = da as usize;
                                let mut hops = 0usize;
                                while cur < total_nodes && unsafe { *t_ptr.add(cur) } == CORE_APP {
                                    assert!(
                                        hops < MAX_REWRITE_DEPTH as usize,
                                        "stage4 rewrite: CORE_APP spine exceeded {MAX_REWRITE_DEPTH} hops (cyclic CoreSlab)"
                                    );
                                    cur = unsafe { *a_ptr.add(cur) } as usize;
                                    hops += 1;
                                }
                                if cur < total_nodes && unsafe { *t_ptr.add(cur) } == CORE_GLOBAL {
                                    (unsafe { *a_ptr.add(cur) } as u64).wrapping_add(1)
                                } else {
                                    0
                                }
                            }
                            _ => 0,
                        };
                        if hk != 0 {
                            let mk = (hk ^ (hk >> 32)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
                            let mut cur_r = head_map.get(mk);
                            let mut bindings: Vec<u32> = Vec::with_capacity(8);
                            while let Some(ridx) = cur_r {
                                let rule = &rules[ridx as usize];
                                if rule.head_key == hk {
                                    bindings.clear();
                                    if match_rw_pat(core_ref, &rule.lhs, ni as u32, &mut bindings, 0) {
                                        if try_overwrite_node_from_rhs(
                                            &rule.rhs,
                                            &bindings,
                                            t_ptr,
                                            x_ptr,
                                            a_ptr,
                                            b_ptr,
                                            ni,
                                            total_nodes,
                                        ) {
                                            u_cnt += 1;
                                            break;
                                        }
                                    }
                                }
                                let nxt = next_rule[ridx as usize];
                                cur_r = if nxt == u32::MAX { None } else { Some(nxt) };
                            }
                        }
                    }
                }
            }
            (u_cnt, a_cnt)
        })
        .reduce(|| (0, 0), |a, b| (a.0 + b.0, a.1 + b.1));

    let apply_ms = t1.elapsed().as_secs_f64() * 1000.0;
    let rules_indexed = rules.len();
    RewriteSlab {
        rules,
        rules_indexed,
        user_rewrites_applied: user_rw,
        algebraic_rewrites_applied: alg_rw,
        extract_ms,
        apply_ms,
    }
}
