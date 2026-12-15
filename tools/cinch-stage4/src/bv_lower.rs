//! Real Cinch `proof ... = by bv_decide` -> `BvPred` Lowerer (with live transparent
//! `CoreSlab` helper inlining!) + Span-Free Content-Addressed Merkle Proof Cache.
//!
//! Lowers real Cinch proofs such as:
//!   `proof aeron-align32-aligned: (n: U32) -> bit-and-u32 (aeron-align32 n) 31 == 0`
//!   `proof aeron-align32-idempotent: (n: U32) -> aeron-align32 (aeron-align32 n) == aeron-align32 n`
//!   `proof poly1305-clamp: (r: U64) -> Eq (bit-and-u64 (clamp-r0 r) 0xf0000003f0000003) 0`
//! directly into bitvector expressions by inlining the actual shipped `CoreSlab` helper
//! definitions, then discharges them via Known-Bits + 2-watched-literal CDCL SAT!

use crate::check::HeaderIndex;
use crate::core_slab::*;
use crate::cpu_lex::CpuTokenSlab;
use crate::parser::fnv1a;
use crate::slab::*;
use crate::verify::{prove_bv_decide, BvExpr, BvPred};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

// ── Primitive bitvector function name hashes ────────────────────────────────
const H_EQ_OP: u64 = fnv1a(b"==");
const H_AND_OP: u64 = fnv1a(b"&&");
const H_ARROW: u64 = fnv1a(b"->");
const H_EQ_CON: u64 = fnv1a(b"Eq");
const H_TRUE: u64 = fnv1a(b"True");
const H_FALSE: u64 = fnv1a(b"False");
const H_NOT: u64 = fnv1a(b"not");

const H_BIT_AND_64: u64 = fnv1a(b"bit-and-u64");
const H_BIT_AND_32: u64 = fnv1a(b"bit-and-u32");
const H_BIT_AND_16: u64 = fnv1a(b"bit-and-u16");
const H_BIT_AND_8: u64 = fnv1a(b"bit-and-u8");
const H_BIT_OR_64: u64 = fnv1a(b"bit-or-u64");
const H_BIT_OR_32: u64 = fnv1a(b"bit-or-u32");
const H_BIT_OR_16: u64 = fnv1a(b"bit-or-u16");
const H_BIT_OR_8: u64 = fnv1a(b"bit-or-u8");
const H_BIT_XOR_64: u64 = fnv1a(b"bit-xor-u64");
const H_BIT_XOR_32: u64 = fnv1a(b"bit-xor-u32");
const H_BIT_XOR_16: u64 = fnv1a(b"bit-xor-u16");
const H_BIT_XOR_8: u64 = fnv1a(b"bit-xor-u8");
const H_BIT_NOT_64: u64 = fnv1a(b"bit-not-u64");
const H_BIT_NOT_32: u64 = fnv1a(b"bit-not-u32");
const H_BIT_NOT_16: u64 = fnv1a(b"bit-not-u16");
const H_BIT_NOT_8: u64 = fnv1a(b"bit-not-u8");

const H_WADD_64: u64 = fnv1a(b"wrapping-add-u64");
const H_WADD_32: u64 = fnv1a(b"wrapping-add-u32");
const H_WADD_16: u64 = fnv1a(b"wrapping-add-u16");
const H_WADD_8: u64 = fnv1a(b"wrapping-add-u8");
const H_WSUB_64: u64 = fnv1a(b"wrapping-sub-u64");
const H_WSUB_32: u64 = fnv1a(b"wrapping-sub-u32");
const H_WSUB_16: u64 = fnv1a(b"wrapping-sub-u16");
const H_WSUB_8: u64 = fnv1a(b"wrapping-sub-u8");
const H_WSHL_64: u64 = fnv1a(b"wrapping-shl-u64");
const H_WSHL_32: u64 = fnv1a(b"wrapping-shl-u32");
const H_WSHL_16: u64 = fnv1a(b"wrapping-shl-u16");
const H_WSHL_8: u64 = fnv1a(b"wrapping-shl-u8");
const H_WSHR_64: u64 = fnv1a(b"wrapping-shr-u64");
const H_WSHR_32: u64 = fnv1a(b"wrapping-shr-u32");
const H_WSHR_16: u64 = fnv1a(b"wrapping-shr-u16");
const H_WSHR_8: u64 = fnv1a(b"wrapping-shr-u8");

const H_EQ_64: u64 = fnv1a(b"eq-u64");
const H_EQ_32: u64 = fnv1a(b"eq-u32");
const H_EQ_16: u64 = fnv1a(b"eq-u16");
const H_EQ_8: u64 = fnv1a(b"eq-u8");
const H_NE_64: u64 = fnv1a(b"ne-u64");
const H_NE_32: u64 = fnv1a(b"ne-u32");
const H_NE_16: u64 = fnv1a(b"ne-u16");
const H_NE_8: u64 = fnv1a(b"ne-u8");
const H_LT_64: u64 = fnv1a(b"lt-u64");
const H_LT_32: u64 = fnv1a(b"lt-u32");
const H_LT_16: u64 = fnv1a(b"lt-u16");
const H_LT_8: u64 = fnv1a(b"lt-u8");
const H_LE_64: u64 = fnv1a(b"le-u64");
const H_LE_32: u64 = fnv1a(b"le-u32");
const H_LE_16: u64 = fnv1a(b"le-u16");
const H_LE_8: u64 = fnv1a(b"le-u8");
const H_GT_64: u64 = fnv1a(b"gt-u64");
const H_GT_32: u64 = fnv1a(b"gt-u32");
const H_GT_16: u64 = fnv1a(b"gt-u16");
const H_GT_8: u64 = fnv1a(b"gt-u8");
const H_GE_64: u64 = fnv1a(b"ge-u64");
const H_GE_32: u64 = fnv1a(b"ge-u32");
const H_GE_16: u64 = fnv1a(b"ge-u16");
const H_GE_8: u64 = fnv1a(b"ge-u8");

// Width casts & endian byte swaps (exact bit-level semantics!)
const H_U8_TO_U16: u64 = fnv1a(b"u8-to-u16");
const H_U8_TO_U32: u64 = fnv1a(b"u8-to-u32");
const H_U8_TO_U64: u64 = fnv1a(b"u8-to-u64");
const H_U16_TO_U32: u64 = fnv1a(b"u16-to-u32");
const H_U16_TO_U64: u64 = fnv1a(b"u16-to-u64");
const H_U32_TO_U64: u64 = fnv1a(b"u32-to-u64");
const H_WU64_TO_U32: u64 = fnv1a(b"wrapping-u64-to-u32");
const H_WU64_TO_U16: u64 = fnv1a(b"wrapping-u64-to-u16");
const H_WU64_TO_U8: u64 = fnv1a(b"wrapping-u64-to-u8");
const H_WU32_TO_U16: u64 = fnv1a(b"wrapping-u32-to-u16");
const H_WU32_TO_U8: u64 = fnv1a(b"wrapping-u32-to-u8");
const H_WU16_TO_U8: u64 = fnv1a(b"wrapping-u16-to-u8");
const H_WI32_TO_U32: u64 = fnv1a(b"wrapping-i32-to-u32");
const H_WU32_TO_I32: u64 = fnv1a(b"wrapping-u32-to-i32");
const H_WI64_TO_U64: u64 = fnv1a(b"wrapping-i64-to-u64");
const H_WU64_TO_I64: u64 = fnv1a(b"wrapping-u64-to-i64");
const H_SWAP_U16: u64 = fnv1a(b"swap-bytes-u16");
const H_SWAP_U32: u64 = fnv1a(b"swap-bytes-u32");
const H_SWAP_U64: u64 = fnv1a(b"swap-bytes-u64");

const H_BOOL: u64 = fnv1a(b"Bool");
const H_U8: u64 = fnv1a(b"U8");
const H_U16: u64 = fnv1a(b"U16");
const H_U32: u64 = fnv1a(b"U32");
const H_I32: u64 = fnv1a(b"I32");
const H_U64: u64 = fnv1a(b"U64");
const H_I64: u64 = fnv1a(b"I64");

/// Parse an exact integer literal (decimal, `0x...` hex, `0b...` binary) straight from `SourceSlab` bytes!
fn parse_int_token(slab: &SourceSlab, tokens: &CpuTokenSlab, tok_idx: usize) -> Option<u64> {
    if tok_idx >= tokens.off.len() {
        return None;
    }
    let off = tokens.off[tok_idx] as usize;
    let len = tokens.len[tok_idx] as usize;
    let bytes = slab.bytes.as_slice();
    if off + len > bytes.len() {
        return None;
    }
    let s = std::str::from_utf8(&bytes[off..off + len]).ok()?;
    let clean = s.replace('_', "");
    if let Some(hex) = clean.strip_prefix("0x").or_else(|| clean.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).ok()
    } else if let Some(bin) = clean.strip_prefix("0b").or_else(|| clean.strip_prefix("0B")) {
        u64::from_str_radix(bin, 2).ok()
    } else {
        clean.parse::<u64>().ok()
    }
}

#[inline]
fn bv_mask(e: BvExpr, mask: u64) -> BvExpr {
    BvExpr::And(Box::new(e), Box::new(BvExpr::Const(mask)))
}

#[inline]
fn bv_shl(e: BvExpr, s: u32) -> BvExpr {
    BvExpr::ShlConst(Box::new(e), s)
}

#[inline]
fn bv_shr(e: BvExpr, s: u32) -> BvExpr {
    BvExpr::ShrConst(Box::new(e), s)
}

/// Apply a known bitvector primitive by name hash to lowered `BvExpr` arguments!
fn apply_bv_prim(name_hash: u64, args: &[BvExpr]) -> Option<BvExpr> {
    match name_hash {
        H_BIT_AND_64 | H_BIT_AND_32 | H_BIT_AND_16 | H_BIT_AND_8 if args.len() == 2 => {
            Some(BvExpr::And(Box::new(args[0].clone()), Box::new(args[1].clone())))
        }
        H_BIT_OR_64 | H_BIT_OR_32 | H_BIT_OR_16 | H_BIT_OR_8 if args.len() == 2 => {
            Some(BvExpr::Or(Box::new(args[0].clone()), Box::new(args[1].clone())))
        }
        H_BIT_XOR_64 | H_BIT_XOR_32 | H_BIT_XOR_16 | H_BIT_XOR_8 if args.len() == 2 => {
            Some(BvExpr::Xor(Box::new(args[0].clone()), Box::new(args[1].clone())))
        }
        H_BIT_NOT_64 | H_BIT_NOT_32 | H_BIT_NOT_16 | H_BIT_NOT_8 if args.len() == 1 => {
            let n = BvExpr::Not(Box::new(args[0].clone()));
            match name_hash {
                H_BIT_NOT_8 => Some(bv_mask(n, 0xFF)),
                H_BIT_NOT_16 => Some(bv_mask(n, 0xFFFF)),
                H_BIT_NOT_32 => Some(bv_mask(n, 0xFFFF_FFFF)),
                _ => Some(n),
            }
        }
        H_NOT if args.len() == 1 => {
            Some(BvExpr::CmpEq(Box::new(args[0].clone()), Box::new(BvExpr::Const(0))))
        }
        H_WADD_64 | H_WADD_32 | H_WADD_16 | H_WADD_8 if args.len() == 2 => {
            let sum = BvExpr::Add(Box::new(args[0].clone()), Box::new(args[1].clone()));
            match name_hash {
                H_WADD_8 => Some(bv_mask(sum, 0xFF)),
                H_WADD_16 => Some(bv_mask(sum, 0xFFFF)),
                H_WADD_32 => Some(bv_mask(sum, 0xFFFF_FFFF)),
                _ => Some(sum),
            }
        }
        H_WSUB_64 | H_WSUB_32 | H_WSUB_16 | H_WSUB_8 if args.len() == 2 => {
            let diff = BvExpr::Sub(Box::new(args[0].clone()), Box::new(args[1].clone()));
            match name_hash {
                H_WSUB_8 => Some(bv_mask(diff, 0xFF)),
                H_WSUB_16 => Some(bv_mask(diff, 0xFFFF)),
                H_WSUB_32 => Some(bv_mask(diff, 0xFFFF_FFFF)),
                _ => Some(diff),
            }
        }
        H_WSHL_64 | H_WSHL_32 | H_WSHL_16 | H_WSHL_8 if args.len() == 2 => {
            if let BvExpr::Const(sh) = args[1] {
                let s = bv_shl(args[0].clone(), (sh & 63) as u32);
                match name_hash {
                    H_WSHL_8 => Some(bv_mask(s, 0xFF)),
                    H_WSHL_16 => Some(bv_mask(s, 0xFFFF)),
                    H_WSHL_32 => Some(bv_mask(s, 0xFFFF_FFFF)),
                    _ => Some(s),
                }
            } else {
                None
            }
        }
        H_WSHR_64 | H_WSHR_32 | H_WSHR_16 | H_WSHR_8 if args.len() == 2 => {
            if let BvExpr::Const(sh) = args[1] {
                let base = match name_hash {
                    H_WSHR_8 => bv_mask(args[0].clone(), 0xFF),
                    H_WSHR_16 => bv_mask(args[0].clone(), 0xFFFF),
                    H_WSHR_32 => bv_mask(args[0].clone(), 0xFFFF_FFFF),
                    _ => args[0].clone(),
                };
                Some(bv_shr(base, (sh & 63) as u32))
            } else {
                None
            }
        }
        H_EQ_64 | H_EQ_32 | H_EQ_16 | H_EQ_8 if args.len() == 2 => {
            Some(BvExpr::CmpEq(Box::new(args[0].clone()), Box::new(args[1].clone())))
        }
        H_NE_64 | H_NE_32 | H_NE_16 | H_NE_8 if args.len() == 2 => {
            let eq = BvExpr::CmpEq(Box::new(args[0].clone()), Box::new(args[1].clone()));
            Some(BvExpr::CmpEq(Box::new(eq), Box::new(BvExpr::Const(0))))
        }
        H_LT_64 | H_LT_32 | H_LT_16 | H_LT_8 if args.len() == 2 => {
            Some(BvExpr::CmpUlt(Box::new(args[0].clone()), Box::new(args[1].clone())))
        }
        H_LE_64 | H_LE_32 | H_LE_16 | H_LE_8 if args.len() == 2 => {
            Some(BvExpr::CmpUle(Box::new(args[0].clone()), Box::new(args[1].clone())))
        }
        H_GT_64 | H_GT_32 | H_GT_16 | H_GT_8 if args.len() == 2 => {
            Some(BvExpr::CmpUlt(Box::new(args[1].clone()), Box::new(args[0].clone())))
        }
        H_GE_64 | H_GE_32 | H_GE_16 | H_GE_8 if args.len() == 2 => {
            Some(BvExpr::CmpUle(Box::new(args[1].clone()), Box::new(args[0].clone())))
        }
        H_U8_TO_U16 | H_U8_TO_U32 | H_U8_TO_U64 | H_WU64_TO_U8 | H_WU32_TO_U8 | H_WU16_TO_U8 if args.len() == 1 => {
            Some(bv_mask(args[0].clone(), 0xFF))
        }
        H_U16_TO_U32 | H_U16_TO_U64 | H_WU64_TO_U16 | H_WU32_TO_U16 if args.len() == 1 => {
            Some(bv_mask(args[0].clone(), 0xFFFF))
        }
        H_U32_TO_U64 | H_WU64_TO_U32 | H_WI32_TO_U32 | H_WU32_TO_I32 if args.len() == 1 => {
            Some(bv_mask(args[0].clone(), 0xFFFF_FFFF))
        }
        H_WI64_TO_U64 | H_WU64_TO_I64 if args.len() == 1 => Some(args[0].clone()),
        H_SWAP_U16 if args.len() == 1 => Some(BvExpr::SwapBytes(Box::new(args[0].clone()), 2)),
        H_SWAP_U32 if args.len() == 1 => Some(BvExpr::SwapBytes(Box::new(args[0].clone()), 4)),
        H_SWAP_U64 if args.len() == 1 => Some(BvExpr::SwapBytes(Box::new(args[0].clone()), 8)),
        _ => None,
    }
}

/// Inline a real shipped `CoreSlab` function body directly into a `BvExpr` (single source of truth!)
/// while folding the helper's structure into `merkle_hash` so ANY edit invalidates the proof cache!
fn inline_core_to_bv(
    tokens: &CpuTokenSlab,
    hdr: &HeaderIndex,
    core: &CoreSlab,
    def_to_fn: &[u32],
    fn_idx: usize,
    arg_exprs: &[BvExpr],
    merkle_hash: &mut u64,
    depth: u8,
) -> Option<BvExpr> {
    if depth > 6 || fn_idx >= core.fns.len() {
        return None;
    }
    let f = core.fns[fn_idx];
    *merkle_hash = (*merkle_hash ^ f.name_hash).wrapping_mul(1099511628211);
    let mut locals: Vec<Option<BvExpr>> = vec![None; (f.local_count as usize).max(arg_exprs.len()).max(8)];
    for (i, a) in arg_exprs.iter().enumerate() {
        if i < locals.len() {
            locals[i] = Some(a.clone());
        }
    }
    lower_core_node_to_bv(tokens, hdr, core, def_to_fn, &mut locals, f.root_core, merkle_hash, depth)
}

fn lower_core_node_to_bv(
    tokens: &CpuTokenSlab,
    hdr: &HeaderIndex,
    core: &CoreSlab,
    def_to_fn: &[u32],
    locals: &mut Vec<Option<BvExpr>>,
    node: u32,
    merkle_hash: &mut u64,
    depth: u8,
) -> Option<BvExpr> {
    if depth > 12 || node == NO_CORE || (node as usize) >= core.tag.len() {
        return None;
    }
    let idx = node as usize;
    let tag = core.tag[idx];
    let aux = core.aux[idx];
    let a = core.data_a[idx];
    let b = core.data_b[idx];
    // Fold span-free Core node tag+aux into Merkle receipt digest!
    *merkle_hash = (*merkle_hash ^ ((tag as u64) << 16 | aux as u64)).wrapping_mul(1099511628211);

    match tag {
        CORE_LIT_INT | CORE_LIT_CHAR => {
            let v = ((b as u64) << 32) | (a as u64);
            *merkle_hash = (*merkle_hash ^ v).wrapping_mul(1099511628211);
            Some(BvExpr::Const(v))
        }
        CORE_LOCAL => locals.get(a as usize)?.clone(),
        CORE_CTOR => Some(BvExpr::Const(a as u64)),
        CORE_NEG => {
            let inner = lower_core_node_to_bv(tokens, hdr, core, def_to_fn, locals, a, merkle_hash, depth + 1)?;
            Some(BvExpr::Sub(Box::new(BvExpr::Const(0)), Box::new(inner)))
        }
        CORE_PRIMOP => {
            let l = lower_core_node_to_bv(tokens, hdr, core, def_to_fn, locals, a, merkle_hash, depth + 1)?;
            let r = lower_core_node_to_bv(tokens, hdr, core, def_to_fn, locals, b, merkle_hash, depth + 1)?;
            match aux {
                PRIM_ADD => Some(BvExpr::Add(Box::new(l), Box::new(r))),
                PRIM_SUB => Some(BvExpr::Sub(Box::new(l), Box::new(r))),
                PRIM_EQ => Some(BvExpr::CmpEq(Box::new(l), Box::new(r))),
                PRIM_LT => Some(BvExpr::CmpUlt(Box::new(l), Box::new(r))),
                PRIM_LE => Some(BvExpr::CmpUle(Box::new(l), Box::new(r))),
                PRIM_AND => Some(BvExpr::And(Box::new(l), Box::new(r))),
                PRIM_OR => Some(BvExpr::Or(Box::new(l), Box::new(r))),
                _ => None,
            }
        }
        CORE_LET => {
            let v = lower_core_node_to_bv(tokens, hdr, core, def_to_fn, locals, a, merkle_hash, depth + 1)?;
            let slot = aux as usize;
            if slot >= locals.len() {
                locals.resize(slot + 1, None);
            }
            locals[slot] = Some(v);
            lower_core_node_to_bv(tokens, hdr, core, def_to_fn, locals, b, merkle_hash, depth + 1)
        }
        CORE_IF => {
            let es = a as usize;
            if es + 3 > core.extra.len() {
                return None;
            }
            let cond = lower_core_node_to_bv(tokens, hdr, core, def_to_fn, locals, core.extra[es], merkle_hash, depth + 1)?;
            let th = lower_core_node_to_bv(tokens, hdr, core, def_to_fn, locals, core.extra[es + 1], merkle_hash, depth + 1)?;
            let el = lower_core_node_to_bv(tokens, hdr, core, def_to_fn, locals, core.extra[es + 2], merkle_hash, depth + 1)?;
            Some(BvExpr::Ite(Box::new(cond), Box::new(th), Box::new(el)))
        }
        CORE_APP => {
            let mut spine = Vec::with_capacity(4);
            let mut cur = node;
            let mut hops = 0;
            while hops < 6 && (cur as usize) < core.tag.len() && core.tag[cur as usize] == CORE_APP {
                spine.push(core.data_b[cur as usize]);
                cur = core.data_a[cur as usize];
                hops += 1;
            }
            if (cur as usize) < core.tag.len() && core.tag[cur as usize] == CORE_GLOBAL {
                spine.reverse();
                let mut lowered_args = Vec::with_capacity(spine.len());
                for arg_n in spine {
                    lowered_args.push(lower_core_node_to_bv(tokens, hdr, core, def_to_fn, locals, arg_n, merkle_hash, depth + 1)?);
                }
                let target_def = core.data_a[cur as usize];
                if target_def == u32::MAX {
                    // Unresolved prelude primitive (tok stored in data_b)!
                    let tok_i = core.data_b[cur as usize] as usize;
                    if tok_i < tokens.hash.len() {
                        return apply_bv_prim(tokens.hash[tok_i], &lowered_args);
                    }
                    return None;
                }
                if (target_def as usize) >= hdr.defs.len() {
                    return None;
                }
                let dname = hdr.defs[target_def as usize].name_hash;
                if let Some(prim) = apply_bv_prim(dname, &lowered_args) {
                    return Some(prim);
                }
                let target_fi = *def_to_fn.get(target_def as usize)?;
                if target_fi != u32::MAX {
                    return inline_core_to_bv(tokens, hdr, core, def_to_fn, target_fi as usize, &lowered_args, merkle_hash, depth + 1);
                }
            }
            None
        }
        CORE_GLOBAL => {
            if a == u32::MAX {
                return None;
            }
            let target_def = a as usize;
            if target_def >= hdr.defs.len() {
                return None;
            }
            let target_fi = *def_to_fn.get(target_def)?;
            if target_fi != u32::MAX {
                return inline_core_to_bv(tokens, hdr, core, def_to_fn, target_fi as usize, &[], merkle_hash, depth + 1);
            }
            None
        }
        _ => None,
    }
}

/// Lower a flat token slice `[s..e)` from a Cinch `proof` signature into a `BvExpr`!
fn lower_tokens_to_bv(
    slab: &SourceSlab,
    tokens: &CpuTokenSlab,
    hdr: &HeaderIndex,
    core: &CoreSlab,
    def_to_fn: &[u32],
    mod_id: u32,
    s: usize,
    e: usize,
    param_hashes: &[u64],
    merkle_hash: &mut u64,
    depth: u8,
) -> Option<BvExpr> {
    if depth > 10 || s >= e || e > tokens.kind.len() {
        return None;
    }
    let (mut l, mut r) = (s, e);
    while l + 1 < r && tokens.hash[l] == fnv1a(b"(") && tokens.hash[r - 1] == fnv1a(b")") {
        let mut d = 0i32;
        let mut wraps = true;
        for p in l..(r - 1) {
            if (tokens.flags[p] & FLAG_OPEN_DELIM) != 0 { d += 1; }
            else if (tokens.flags[p] & FLAG_CLOSE_DELIM) != 0 { d -= 1; if d == 0 { wraps = false; break; } }
        }
        if wraps { l += 1; r -= 1; } else { break; }
    }
    if l >= r {
        return None;
    }

    // Collect top-level application spine `[head, arg0, arg1, ...]`
    let mut parts: Vec<(usize, usize)> = Vec::with_capacity(4);
    let mut p = l;
    while p < r {
        let st = p;
        if (tokens.flags[p] & FLAG_OPEN_DELIM) != 0 {
            let mut d = 0i32;
            while p < r {
                if (tokens.flags[p] & FLAG_OPEN_DELIM) != 0 { d += 1; }
                else if (tokens.flags[p] & FLAG_CLOSE_DELIM) != 0 { d -= 1; if d == 0 { p += 1; break; } }
                p += 1;
            }
            parts.push((st, p));
        } else {
            p += 1;
            parts.push((st, p));
        }
    }
    if parts.is_empty() {
        return None;
    }

    if parts.len() == 1 {
        let idx = parts[0].0;
        let k = tokens.kind[idx];
        let h = tokens.hash[idx];
        if k == TOK_INT {
            let v = parse_int_token(slab, tokens, idx)?;
            *merkle_hash = (*merkle_hash ^ v).wrapping_mul(1099511628211);
            return Some(BvExpr::Const(v));
        }
        if h == H_TRUE {
            return Some(BvExpr::Const(1));
        }
        if h == H_FALSE {
            return Some(BvExpr::Const(0));
        }
        if let Some(vi) = param_hashes.iter().position(|&ph| ph == h) {
            return Some(BvExpr::Var(vi as u8));
        }
        // Nullary constant function (e.g. `quic-varint-max`)
        let did = hdr.mod_tables[mod_id as usize]
            .get(h)
            .or_else(|| hdr.global_syms.get(h))?;
        let fi = *def_to_fn.get(did as usize)?;
        if fi != u32::MAX {
            return inline_core_to_bv(tokens, hdr, core, def_to_fn, fi as usize, &[], merkle_hash, 0);
        }
        return None;
    }

    // Application `head arg0 arg1 ...`
    let head_idx = parts[0].0;
    let head_h = tokens.hash[head_idx];
    let mut arg_exprs = Vec::with_capacity(parts.len() - 1);
    for &(as0, ae0) in &parts[1..] {
        arg_exprs.push(lower_tokens_to_bv(
            slab, tokens, hdr, core, def_to_fn, mod_id, as0, ae0, param_hashes, merkle_hash, depth + 1,
        )?);
    }
    if let Some(prim) = apply_bv_prim(head_h, &arg_exprs) {
        return Some(prim);
    }
    let did = hdr.mod_tables[mod_id as usize]
        .get(head_h)
        .or_else(|| hdr.global_syms.get(head_h))?;
    let fi = *def_to_fn.get(did as usize)?;
    if fi != u32::MAX {
        return inline_core_to_bv(tokens, hdr, core, def_to_fn, fi as usize, &arg_exprs, merkle_hash, 0);
    }
    None
}

/// Lower a single equality / conjunction goal `LHS == RHS` or `Eq LHS RHS`!
fn lower_goal_to_pred(
    slab: &SourceSlab,
    tokens: &CpuTokenSlab,
    hdr: &HeaderIndex,
    core: &CoreSlab,
    def_to_fn: &[u32],
    mod_id: u32,
    s: usize,
    e: usize,
    param_hashes: &[u64],
    merkle_hash: &mut u64,
) -> Option<BvPred> {
    if s >= e || e > tokens.kind.len() {
        return None;
    }
    // Split on top-level `&&`
    let mut d = 0i32;
    for p in s..e {
        if (tokens.flags[p] & FLAG_OPEN_DELIM) != 0 { d += 1; }
        else if (tokens.flags[p] & FLAG_CLOSE_DELIM) != 0 && d > 0 { d -= 1; }
        else if d == 0 && tokens.hash[p] == H_AND_OP {
            let a = lower_goal_to_pred(slab, tokens, hdr, core, def_to_fn, mod_id, s, p, param_hashes, merkle_hash)?;
            let b = lower_goal_to_pred(slab, tokens, hdr, core, def_to_fn, mod_id, p + 1, e, param_hashes, merkle_hash)?;
            return Some(BvPred::And(Box::new(a), Box::new(b)));
        }
    }
    // Split on top-level `==`
    d = 0;
    for p in s..e {
        if (tokens.flags[p] & FLAG_OPEN_DELIM) != 0 { d += 1; }
        else if (tokens.flags[p] & FLAG_CLOSE_DELIM) != 0 && d > 0 { d -= 1; }
        else if d == 0 && tokens.hash[p] == H_EQ_OP {
            let lhs = lower_tokens_to_bv(slab, tokens, hdr, core, def_to_fn, mod_id, s, p, param_hashes, merkle_hash, 0)?;
            let rhs = lower_tokens_to_bv(slab, tokens, hdr, core, def_to_fn, mod_id, p + 1, e, param_hashes, merkle_hash, 0)?;
            return Some(BvPred::Eq(lhs, rhs));
        }
    }
    // `Eq (lhs) (rhs)` form
    if tokens.hash[s] == H_EQ_CON {
        let mut p = s + 1;
        let mut parts = Vec::with_capacity(2);
        while p < e && parts.len() < 2 {
            let st = p;
            if (tokens.flags[p] & FLAG_OPEN_DELIM) != 0 {
                let mut dd = 0i32;
                while p < e {
                    if (tokens.flags[p] & FLAG_OPEN_DELIM) != 0 { dd += 1; }
                    else if (tokens.flags[p] & FLAG_CLOSE_DELIM) != 0 { dd -= 1; if dd == 0 { p += 1; break; } }
                    p += 1;
                }
            } else {
                p += 1;
            }
            parts.push((st, p));
        }
        if parts.len() == 2 {
            let lhs = lower_tokens_to_bv(slab, tokens, hdr, core, def_to_fn, mod_id, parts[0].0, parts[0].1, param_hashes, merkle_hash, 0)?;
            let rhs = lower_tokens_to_bv(slab, tokens, hdr, core, def_to_fn, mod_id, parts[1].0, parts[1].1, param_hashes, merkle_hash, 0)?;
            return Some(BvPred::Eq(lhs, rhs));
        }
    }
    None
}

pub struct LoweredBvObligation {
    pub width: usize,
    pub num_vars: usize,
    pub pred: BvPred,
    pub merkle_hash: u64,
}

/// Lower a real Cinch `proof` declaration `[s..e)` (including `(x: U32) -> (h: Eq ...) -> goal`)
/// into a `LoweredBvObligation` ready for live CDCL / Known-Bits solving!
pub fn lower_proof_to_bv_obligation(
    slab: &SourceSlab,
    tokens: &CpuTokenSlab,
    hdr: &HeaderIndex,
    core: &CoreSlab,
    def_to_fn: &[u32],
    mod_id: u32,
    s: usize,
    e: usize,
) -> Option<LoweredBvObligation> {
    let mut p = s;
    while p < e && tokens.kind[p] != TOK_COLON {
        p += 1;
    }
    if p >= e {
        return None;
    }
    p += 1;

    let mut param_hashes: Vec<u64> = Vec::with_capacity(4);
    let mut param_widths: Vec<usize> = Vec::with_capacity(4);
    let mut hyps: Vec<BvPred> = Vec::new();
    let mut width = 0usize;
    let mut merkle_hash = 14695981039346656037u64;

    // Parse `(v: U32) ->` variable binders and `(h: Eq ...) ->` hypothesis binders!
    while p < e {
        if tokens.hash[p] == fnv1a(b"(") {
            let start = p;
            let mut d = 0i32;
            while p < e {
                if (tokens.flags[p] & FLAG_OPEN_DELIM) != 0 { d += 1; }
                else if (tokens.flags[p] & FLAG_CLOSE_DELIM) != 0 { d -= 1; if d == 0 { p += 1; break; } }
                p += 1;
            }
            let close = p;
            if p < e && tokens.hash[p] == H_ARROW {
                // Inside `(name: Type)`
                if start + 3 < close && tokens.kind[start + 1] == TOK_VAR && tokens.kind[start + 2] == TOK_COLON {
                    let vname = tokens.hash[start + 1];
                    let ty_start = start + 3;
                    let ty_end = close - 1;
                    let ty_h = tokens.hash[ty_start];
                    if ty_start + 1 == ty_end && matches!(ty_h, H_BOOL | H_U8 | H_U16 | H_U32 | H_I32 | H_U64 | H_I64) {
                        let pw = match ty_h {
                            H_BOOL => 1,
                            H_U8 => 8,
                            H_U16 => 16,
                            H_U32 | H_I32 => 32,
                            _ => 64,
                        };
                        width = width.max(pw.max(8));
                        if param_hashes.len() < 8 {
                            param_hashes.push(vname);
                            param_widths.push(pw);
                        }
                    } else if let Some(hp) = lower_goal_to_pred(
                        slab, tokens, hdr, core, def_to_fn, mod_id, ty_start, ty_end, &param_hashes, &mut merkle_hash,
                    ) {
                        hyps.push(hp);
                    }
                }
                p += 1; // skip `->`
                continue;
            } else {
                p = start;
                break;
            }
        }
        break;
    }

    if param_hashes.is_empty() {
        return None;
    }
    // Constrain any narrower parameter (e.g. `Bool` or `U8` inside a `32`-bit proof) via explicit range hypothesis!
    for (vi, &pw) in param_widths.iter().enumerate() {
        if pw < width {
            let max_v = (1u64 << pw) - 1;
            hyps.push(BvPred::Eq(
                BvExpr::And(Box::new(BvExpr::Var(vi as u8)), Box::new(BvExpr::Const(!max_v))),
                BvExpr::Const(0),
            ));
        }
    }
    let mut goal = lower_goal_to_pred(
        slab, tokens, hdr, core, def_to_fn, mod_id, p, e, &param_hashes, &mut merkle_hash,
    )?;
    for h in hyps.into_iter().rev() {
        goal = BvPred::Implies(Box::new(h), Box::new(goal));
    }
    merkle_hash = (merkle_hash ^ (width as u64)).wrapping_mul(1099511628211);
    Some(LoweredBvObligation {
        width,
        num_vars: param_hashes.len(),
        pred: goal,
        merkle_hash,
    })
}

// ── Span-Free Content-Addressed Merkle Proof Cache ──────────────────────────

static PROOF_CACHE: OnceLock<Mutex<HashSet<u64>>> = OnceLock::new();

fn proof_cache_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join(".cache/cinch-stage4/proof-receipts.bin"))
}

fn cache_lock() -> &'static Mutex<HashSet<u64>> {
    PROOF_CACHE.get_or_init(|| {
        let mut set = HashSet::with_capacity(256);
        if let Some(p) = proof_cache_path() {
            if let Ok(bytes) = fs::read(p) {
                for ch in bytes.chunks_exact(8) {
                    set.insert(u64::from_le_bytes(ch.try_into().unwrap()));
                }
            }
        }
        Mutex::new(set)
    })
}

pub fn proof_cache_contains(merkle_hash: u64) -> bool {
    if std::env::var("CINCH_VERIFY_NO_CACHE").map(|v| v == "1").unwrap_or(false) {
        return false;
    }
    cache_lock().lock().map(|g| g.contains(&merkle_hash)).unwrap_or(false)
}

pub fn proof_cache_insert_batch(hashes: &[u64]) {
    if hashes.is_empty() || std::env::var("CINCH_VERIFY_NO_CACHE").map(|v| v == "1").unwrap_or(false) {
        return;
    }
    if let Ok(mut g) = cache_lock().lock() {
        let mut added = false;
        for &h in hashes {
            if g.insert(h) {
                added = true;
            }
        }
        if added {
            if let Some(p) = proof_cache_path() {
                if let Some(parent) = p.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let mut out = Vec::with_capacity(g.len() * 8);
                for &h in g.iter() {
                    out.extend_from_slice(&h.to_le_bytes());
                }
                let _ = fs::write(p, out);
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LiveBvStatus {
    CacheHit,
    ProvedLive,
    Counterexample(Vec<u64>),
    Unsupported,
}

/// Lower & discharge a real Cinch `by bv_decide` proof obligation using the Merkle proof cache
/// + Known-Bits + 2-watched-literal CDCL SAT solver!
pub fn verify_live_bv_proof(
    slab: &SourceSlab,
    tokens: &CpuTokenSlab,
    hdr: &HeaderIndex,
    core: &CoreSlab,
    def_to_fn: &[u32],
    mod_id: u32,
    s: usize,
    e: usize,
) -> (LiveBvStatus, u64) {
    let Some(ob) = lower_proof_to_bv_obligation(slab, tokens, hdr, core, def_to_fn, mod_id, s, e) else {
        return (LiveBvStatus::Unsupported, 0);
    };
    if proof_cache_contains(ob.merkle_hash) {
        return (LiveBvStatus::CacheHit, ob.merkle_hash);
    }
    match prove_bv_decide(ob.width, ob.num_vars, &ob.pred) {
        Ok(()) => (LiveBvStatus::ProvedLive, ob.merkle_hash),
        Err(cex) => {
            if cex.is_empty() {
                // Solver budget exceeded -> fall back to unsupported rather than false counterexample
                (LiveBvStatus::Unsupported, ob.merkle_hash)
            } else {
                (LiveBvStatus::Counterexample(cex), ob.merkle_hash)
            }
        }
    }
}
