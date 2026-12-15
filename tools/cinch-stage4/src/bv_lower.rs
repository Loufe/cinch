//! Real Cinch `proof ... = by bv_decide` -> Flat `BvDag` Lowerer (with live transparent
//! `CoreSlab` helper inlining, 128-bit arithmetic, SIMD lane ops, flat POD record &
//! type-alias lowering, `CORE_CASE` lowering, and span-free Merkle proof caching).

use crate::ast_slab::*;
use crate::check::HeaderIndex;
use crate::core_slab::*;
use crate::cpu_lex::CpuTokenSlab;
use crate::parser::fnv1a;
use crate::slab::*;
use crate::verify::{prove_bv_dag, BvDag, BvDagPred, BvId, BvNode};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

// ── Primitive bitvector function name hashes ────────────────────────────────
const H_EQ_OP: u64 = fnv1a(b"==");
const H_AND_OP: u64 = fnv1a(b"&&");
const H_OR_OP: u64 = fnv1a(b"||");
const H_ARROW: u64 = fnv1a(b"->");
const H_EQ_CON: u64 = fnv1a(b"Eq");
const H_TRUE: u64 = fnv1a(b"True");
const H_FALSE: u64 = fnv1a(b"False");
const H_NOT: u64 = fnv1a(b"not");
const H_WILD: u64 = fnv1a(b"_");

const H_BIT_AND_128: u64 = fnv1a(b"bit-and-u128");
const H_BIT_AND_64: u64 = fnv1a(b"bit-and-u64");
const H_BIT_AND_32: u64 = fnv1a(b"bit-and-u32");
const H_BIT_AND_16: u64 = fnv1a(b"bit-and-u16");
const H_BIT_AND_8: u64 = fnv1a(b"bit-and-u8");
const H_BIT_AND_I64: u64 = fnv1a(b"bit-and-i64");
const H_BIT_AND_I32: u64 = fnv1a(b"bit-and-i32");

const H_BIT_OR_128: u64 = fnv1a(b"bit-or-u128");
const H_BIT_OR_64: u64 = fnv1a(b"bit-or-u64");
const H_BIT_OR_32: u64 = fnv1a(b"bit-or-u32");
const H_BIT_OR_16: u64 = fnv1a(b"bit-or-u16");
const H_BIT_OR_8: u64 = fnv1a(b"bit-or-u8");
const H_BIT_OR_I64: u64 = fnv1a(b"bit-or-i64");
const H_BIT_OR_I32: u64 = fnv1a(b"bit-or-i32");

const H_BIT_XOR_128: u64 = fnv1a(b"bit-xor-u128");
const H_BIT_XOR_64: u64 = fnv1a(b"bit-xor-u64");
const H_BIT_XOR_32: u64 = fnv1a(b"bit-xor-u32");
const H_BIT_XOR_16: u64 = fnv1a(b"bit-xor-u16");
const H_BIT_XOR_8: u64 = fnv1a(b"bit-xor-u8");

const H_BIT_NOT_128: u64 = fnv1a(b"bit-not-u128");
const H_BIT_NOT_64: u64 = fnv1a(b"bit-not-u64");
const H_BIT_NOT_32: u64 = fnv1a(b"bit-not-u32");
const H_BIT_NOT_16: u64 = fnv1a(b"bit-not-u16");
const H_BIT_NOT_8: u64 = fnv1a(b"bit-not-u8");

const H_WADD_128: u64 = fnv1a(b"wrapping-add-u128");
const H_WADD_64: u64 = fnv1a(b"wrapping-add-u64");
const H_WADD_32: u64 = fnv1a(b"wrapping-add-u32");
const H_WADD_16: u64 = fnv1a(b"wrapping-add-u16");
const H_WADD_8: u64 = fnv1a(b"wrapping-add-u8");
const H_WADD_I64: u64 = fnv1a(b"wrapping-add-i64");
const H_WADD_I32: u64 = fnv1a(b"wrapping-add-i32");

const H_WSUB_128: u64 = fnv1a(b"wrapping-sub-u128");
const H_WSUB_64: u64 = fnv1a(b"wrapping-sub-u64");
const H_WSUB_32: u64 = fnv1a(b"wrapping-sub-u32");
const H_WSUB_16: u64 = fnv1a(b"wrapping-sub-u16");
const H_WSUB_8: u64 = fnv1a(b"wrapping-sub-u8");
const H_WSUB_I64: u64 = fnv1a(b"wrapping-sub-i64");
const H_WSUB_I32: u64 = fnv1a(b"wrapping-sub-i32");

const H_WSHL_128: u64 = fnv1a(b"wrapping-shl-u128");
const H_WSHL_64: u64 = fnv1a(b"wrapping-shl-u64");
const H_WSHL_32: u64 = fnv1a(b"wrapping-shl-u32");
const H_WSHL_16: u64 = fnv1a(b"wrapping-shl-u16");
const H_WSHL_8: u64 = fnv1a(b"wrapping-shl-u8");
const H_WSHL_I64: u64 = fnv1a(b"wrapping-shl-i64");
const H_WSHL_I32: u64 = fnv1a(b"wrapping-shl-i32");

const H_WSHR_128: u64 = fnv1a(b"wrapping-shr-u128");
const H_WSHR_64: u64 = fnv1a(b"wrapping-shr-u64");
const H_WSHR_32: u64 = fnv1a(b"wrapping-shr-u32");
const H_WSHR_16: u64 = fnv1a(b"wrapping-shr-u16");
const H_WSHR_8: u64 = fnv1a(b"wrapping-shr-u8");
const H_WSHR_I64: u64 = fnv1a(b"wrapping-shr-i64");
const H_WSHR_I32: u64 = fnv1a(b"wrapping-shr-i32");

const H_ROTL_128: u64 = fnv1a(b"rotate-left-u128");
const H_ROTL_64: u64 = fnv1a(b"rotate-left-u64");
const H_ROTL_32: u64 = fnv1a(b"rotate-left-u32");
const H_ROTL_16: u64 = fnv1a(b"rotate-left-u16");
const H_ROTL_8: u64 = fnv1a(b"rotate-left-u8");
const H_ROTR_128: u64 = fnv1a(b"rotate-right-u128");
const H_ROTR_64: u64 = fnv1a(b"rotate-right-u64");
const H_ROTR_32: u64 = fnv1a(b"rotate-right-u32");
const H_ROTR_16: u64 = fnv1a(b"rotate-right-u16");
const H_ROTR_8: u64 = fnv1a(b"rotate-right-u8");

const H_EQ_128: u64 = fnv1a(b"eq-u128");
const H_EQ_64: u64 = fnv1a(b"eq-u64");
const H_EQ_32: u64 = fnv1a(b"eq-u32");
const H_EQ_16: u64 = fnv1a(b"eq-u16");
const H_EQ_8: u64 = fnv1a(b"eq-u8");
const H_EQ_I64: u64 = fnv1a(b"eq-i64");
const H_EQ_I32: u64 = fnv1a(b"eq-i32");
const H_NE_128: u64 = fnv1a(b"ne-u128");
const H_NE_64: u64 = fnv1a(b"ne-u64");
const H_NE_32: u64 = fnv1a(b"ne-u32");
const H_NE_16: u64 = fnv1a(b"ne-u16");
const H_NE_8: u64 = fnv1a(b"ne-u8");
const H_NE_I64: u64 = fnv1a(b"ne-i64");
const H_NE_I32: u64 = fnv1a(b"ne-i32");
const H_LT_128: u64 = fnv1a(b"lt-u128");
const H_LT_64: u64 = fnv1a(b"lt-u64");
const H_LT_32: u64 = fnv1a(b"lt-u32");
const H_LT_16: u64 = fnv1a(b"lt-u16");
const H_LT_8: u64 = fnv1a(b"lt-u8");
const H_LT_I64: u64 = fnv1a(b"lt-i64");
const H_LT_I32: u64 = fnv1a(b"lt-i32");
const H_LE_128: u64 = fnv1a(b"le-u128");
const H_LE_64: u64 = fnv1a(b"le-u64");
const H_LE_32: u64 = fnv1a(b"le-u32");
const H_LE_16: u64 = fnv1a(b"le-u16");
const H_LE_8: u64 = fnv1a(b"le-u8");
const H_LE_I64: u64 = fnv1a(b"le-i64");
const H_LE_I32: u64 = fnv1a(b"le-i32");
const H_GT_128: u64 = fnv1a(b"gt-u128");
const H_GT_64: u64 = fnv1a(b"gt-u64");
const H_GT_32: u64 = fnv1a(b"gt-u32");
const H_GT_16: u64 = fnv1a(b"gt-u16");
const H_GT_8: u64 = fnv1a(b"gt-u8");
const H_GT_I64: u64 = fnv1a(b"gt-i64");
const H_GT_I32: u64 = fnv1a(b"gt-i32");
const H_GE_128: u64 = fnv1a(b"ge-u128");
const H_GE_64: u64 = fnv1a(b"ge-u64");
const H_GE_32: u64 = fnv1a(b"ge-u32");
const H_GE_16: u64 = fnv1a(b"ge-u16");
const H_GE_8: u64 = fnv1a(b"ge-u8");
const H_GE_I64: u64 = fnv1a(b"ge-i64");
const H_GE_I32: u64 = fnv1a(b"ge-i32");

const H_U8_TO_U16: u64 = fnv1a(b"u8-to-u16");
const H_U8_TO_U32: u64 = fnv1a(b"u8-to-u32");
const H_U8_TO_U64: u64 = fnv1a(b"u8-to-u64");
const H_U8_TO_U128: u64 = fnv1a(b"u8-to-u128");
const H_U16_TO_U32: u64 = fnv1a(b"u16-to-u32");
const H_U16_TO_U64: u64 = fnv1a(b"u16-to-u64");
const H_U16_TO_U128: u64 = fnv1a(b"u16-to-u128");
const H_U32_TO_U64: u64 = fnv1a(b"u32-to-u64");
const H_U32_TO_U128: u64 = fnv1a(b"u32-to-u128");
const H_U64_TO_U128: u64 = fnv1a(b"u64-to-u128");
const H_I32_TO_I64: u64 = fnv1a(b"i32-to-i64");
const H_WU128_TO_U64: u64 = fnv1a(b"wrapping-u128-to-u64");
const H_WU128_TO_U32: u64 = fnv1a(b"wrapping-u128-to-u32");
const H_WU128_TO_U16: u64 = fnv1a(b"wrapping-u128-to-u16");
const H_WU128_TO_U8: u64 = fnv1a(b"wrapping-u128-to-u8");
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
const H_WI64_TO_I32: u64 = fnv1a(b"wrapping-i64-to-i32");
const H_WI64_TO_U32: u64 = fnv1a(b"wrapping-i64-to-u32");
const H_WU32_TO_I64: u64 = fnv1a(b"u32-to-i64");
const H_U128_FROM_PAIR: u64 = fnv1a(b"u128-from-u64-pair");
const H_U128_FROM_PARTS: u64 = fnv1a(b"u128-from-parts");
const H_U128_LO: u64 = fnv1a(b"u128-lo");
const H_U128_HI: u64 = fnv1a(b"u128-hi");
const H_SWAP_U16: u64 = fnv1a(b"swap-bytes-u16");
const H_SWAP_U32: u64 = fnv1a(b"swap-bytes-u32");
const H_SWAP_U64: u64 = fnv1a(b"swap-bytes-u64");
const H_SWAP_U128: u64 = fnv1a(b"swap-bytes-u128");
const H_SAT_ADD_64: u64 = fnv1a(b"saturating-add-u64");
const H_SAT_SUB_64: u64 = fnv1a(b"saturating-sub-u64");
const H_SAT_ADD_32: u64 = fnv1a(b"saturating-add-u32");
const H_SAT_SUB_32: u64 = fnv1a(b"saturating-sub-u32");
const H_MUL_U32_WIDE: u64 = fnv1a(b"mul-u32-wide");
const H_SIMD_U8X16_SPLAT: u64 = fnv1a(b"simd-u8x16-splat");
const H_SIMD_U32X4_SPLAT: u64 = fnv1a(b"simd-u32x4-splat");
const H_SIMD_U32X4_ROTR: u64 = fnv1a(b"simd-u32x4-rotr");
const H_SIMD_U32X4_ROTL: u64 = fnv1a(b"simd-u32x4-rotl");
const H_SIMD_U8X16_ADD: u64 = fnv1a(b"simd-u8x16-add");
const H_SIMD_U8X16_CMPGT: u64 = fnv1a(b"simd-u8x16-cmpgt");
const H_SIMD_EOR3_128: u64 = fnv1a(b"simd-eor3-u128");

const H_BOOL: u64 = fnv1a(b"Bool");
const H_U8: u64 = fnv1a(b"U8");
const H_I8: u64 = fnv1a(b"I8");
const H_U16: u64 = fnv1a(b"U16");
const H_I16: u64 = fnv1a(b"I16");
const H_U32: u64 = fnv1a(b"U32");
const H_I32: u64 = fnv1a(b"I32");
const H_U64: u64 = fnv1a(b"U64");
const H_I64: u64 = fnv1a(b"I64");
const H_U128: u64 = fnv1a(b"U128");

fn scalar_type_width(ty_h: u64) -> Option<usize> {
    match ty_h {
        H_BOOL => Some(1),
        H_U8 | H_I8 => Some(8),
        H_U16 | H_I16 => Some(16),
        H_U32 | H_I32 => Some(32),
        H_U64 | H_I64 => Some(64),
        H_U128 => Some(128),
        _ => None,
    }
}

/// Precomputed type-alias + flat POD record schema table built once per compile (< 0.3 ms)!
pub struct BvTypeEnv {
    pub scalar_aliases: HashMap<u64, usize>,
    pub record_fields: HashMap<u64, Vec<usize>>,
    pub field_indices: HashMap<u32, usize>,
    pub pat_int_map: HashMap<u32, u128>,
}

impl BvTypeEnv {
    pub fn build(tokens: &CpuTokenSlab, ast: &AstSlab, field_indices: HashMap<u32, usize>) -> Self {
        let mut scalar_aliases = HashMap::with_capacity(64);
        let mut record_fields = HashMap::with_capacity(128);

        for m in &ast.decl_metas {
            if m.decl_tag == AST_DECL_TYPE_ALIAS {
                let d_span = tokens.decls[m.decl_idx as usize];
                let s = d_span.tok_start as usize;
                let e = (d_span.tok_start + d_span.tok_len) as usize;
                if s < e && e <= tokens.hash.len() {
                    let mut p = s;
                    while p + 1 < e && tokens.hash[p] != fnv1a(b"=") {
                        p += 1;
                    }
                    if p + 1 < e {
                        let mut q = p + 1;
                        while q < e && tokens.kind[q] != TOK_CON && tokens.kind[q] != TOK_VAR {
                            q += 1;
                        }
                        if q < e {
                            if let Some(w) = scalar_type_width(tokens.hash[q]) {
                                scalar_aliases.insert(m.name_hash, w);
                            }
                        }
                    }
                }
            }
        }

        for m in &ast.decl_metas {
            if m.decl_tag == AST_DECL_RECORD {
                let d_span = tokens.decls[m.decl_idx as usize];
                let s = d_span.tok_start as usize;
                let e = (d_span.tok_start + d_span.tok_len) as usize;
                if s >= e || e > tokens.hash.len() {
                    continue;
                }
                let mut p = s;
                while p < e && tokens.hash[p] != fnv1a(b"{") {
                    p += 1;
                }
                if p >= e {
                    continue;
                }
                p += 1;
                let mut widths = Vec::new();
                let mut all_scalar = true;
                while p < e && tokens.hash[p] != fnv1a(b"}") {
                    if tokens.kind[p] == TOK_VAR && p + 2 < e && tokens.kind[p + 1] == TOK_COLON {
                        let ty_h = tokens.hash[p + 2];
                        if let Some(w) = scalar_type_width(ty_h).or_else(|| scalar_aliases.get(&ty_h).copied()) {
                            widths.push(w);
                        } else {
                            all_scalar = false;
                            break;
                        }
                        p += 3;
                        while p < e && tokens.hash[p] != fnv1a(b",") && tokens.hash[p] != fnv1a(b"}") {
                            p += 1;
                        }
                        if p < e && tokens.hash[p] == fnv1a(b",") {
                            p += 1;
                        }
                    } else {
                        p += 1;
                    }
                }
                if all_scalar && !widths.is_empty() && widths.len() <= 16 {
                    record_fields.insert(m.name_hash, widths);
                }
            }
        }

        let mut pat_int_map = HashMap::with_capacity(264);
        for v in 0u128..=255 {
            let s = v.to_string();
            pat_int_map.insert(fnv1a(s.as_bytes()) as u32, v);
        }
        pat_int_map.insert(H_TRUE as u32, 1);
        pat_int_map.insert(H_FALSE as u32, 0);

        Self {
            scalar_aliases,
            record_fields,
            field_indices,
            pat_int_map,
        }
    }
}

/// Symbolic DAG value: either a 4-byte `BvId` handle or a flat multi-field POD record!
#[derive(Clone, Debug)]
enum BvVal {
    Scalar(BvId),
    Record(Vec<BvId>),
}

impl BvVal {
    fn as_scalar(&self) -> Option<BvId> {
        match *self {
            BvVal::Scalar(id) => Some(id),
            BvVal::Record(_) => None,
        }
    }
}

fn parse_int_token(slab: &SourceSlab, tokens: &CpuTokenSlab, tok_idx: usize) -> Option<u128> {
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
        u128::from_str_radix(hex, 16).ok()
    } else if let Some(bin) = clean.strip_prefix("0b").or_else(|| clean.strip_prefix("0B")) {
        u128::from_str_radix(bin, 2).ok()
    } else {
        clean.parse::<u128>().ok()
    }
}

#[inline]
fn dag_mask(dag: &mut BvDag, e: BvId, mask: u128) -> BvId {
    if let Some(v) = dag.const_val(e) {
        return dag.c(v & mask);
    }
    let m = dag.c(mask);
    dag.push(BvNode::And(e, m))
}

#[inline]
fn dag_sign_flip(dag: &mut BvDag, e: BvId, bits: u32) -> BvId {
    let sign_bit = 1u128 << (bits - 1);
    let mask = if bits == 128 { u128::MAX } else { (1u128 << bits) - 1 };
    let lo = dag_mask(dag, e, mask);
    let sb = dag.c(sign_bit);
    dag.push(BvNode::Xor(lo, sb))
}

fn apply_bv_prim(dag: &mut BvDag, name_hash: u64, args: &[BvId], needs_u128: &mut bool) -> Option<BvId> {
    match name_hash {
        H_BIT_AND_128 | H_BIT_OR_128 | H_BIT_XOR_128 | H_BIT_NOT_128
        | H_WADD_128 | H_WSUB_128 | H_WSHL_128 | H_WSHR_128
        | H_ROTL_128 | H_ROTR_128 | H_SWAP_U128
        | H_EQ_128 | H_NE_128 | H_LT_128 | H_LE_128 | H_GT_128 | H_GE_128
        | H_U8_TO_U128 | H_U16_TO_U128 | H_U32_TO_U128 | H_U64_TO_U128
        | H_WU128_TO_U64 | H_WU128_TO_U32 | H_WU128_TO_U16 | H_WU128_TO_U8
        | H_U128_FROM_PAIR | H_U128_FROM_PARTS | H_U128_LO | H_U128_HI
        | H_SIMD_U8X16_SPLAT | H_SIMD_U32X4_SPLAT | H_SIMD_U32X4_ROTR | H_SIMD_U32X4_ROTL
        | H_SIMD_U8X16_ADD | H_SIMD_U8X16_CMPGT | H_SIMD_EOR3_128 => {
            *needs_u128 = true;
        }
        _ => {}
    }
    match name_hash {
        H_BIT_AND_128 | H_BIT_AND_64 | H_BIT_AND_32 | H_BIT_AND_16 | H_BIT_AND_8 | H_BIT_AND_I64 | H_BIT_AND_I32
            if args.len() == 2 =>
        {
            Some(dag.push(BvNode::And(args[0], args[1])))
        }
        H_BIT_OR_128 | H_BIT_OR_64 | H_BIT_OR_32 | H_BIT_OR_16 | H_BIT_OR_8 | H_BIT_OR_I64 | H_BIT_OR_I32
            if args.len() == 2 =>
        {
            Some(dag.push(BvNode::Or(args[0], args[1])))
        }
        H_BIT_XOR_128 | H_BIT_XOR_64 | H_BIT_XOR_32 | H_BIT_XOR_16 | H_BIT_XOR_8 if args.len() == 2 => {
            Some(dag.push(BvNode::Xor(args[0], args[1])))
        }
        H_BIT_NOT_128 | H_BIT_NOT_64 | H_BIT_NOT_32 | H_BIT_NOT_16 | H_BIT_NOT_8 if args.len() == 1 => {
            let n = dag.push(BvNode::Not(args[0]));
            match name_hash {
                H_BIT_NOT_8 => Some(dag_mask(dag, n, 0xFF)),
                H_BIT_NOT_16 => Some(dag_mask(dag, n, 0xFFFF)),
                H_BIT_NOT_32 => Some(dag_mask(dag, n, 0xFFFF_FFFF)),
                H_BIT_NOT_64 => Some(dag_mask(dag, n, u64::MAX as u128)),
                _ => Some(n),
            }
        }
        H_NOT if args.len() == 1 => {
            let z = dag.c(0);
            Some(dag.push(BvNode::CmpEq(args[0], z)))
        }
        H_WADD_128 | H_WADD_64 | H_WADD_32 | H_WADD_16 | H_WADD_8 | H_WADD_I64 | H_WADD_I32 if args.len() == 2 => {
            let sum = dag.push(BvNode::Add(args[0], args[1]));
            match name_hash {
                H_WADD_8 => Some(dag_mask(dag, sum, 0xFF)),
                H_WADD_16 => Some(dag_mask(dag, sum, 0xFFFF)),
                H_WADD_32 | H_WADD_I32 => Some(dag_mask(dag, sum, 0xFFFF_FFFF)),
                H_WADD_64 | H_WADD_I64 => Some(dag_mask(dag, sum, u64::MAX as u128)),
                _ => Some(sum),
            }
        }
        H_WSUB_128 | H_WSUB_64 | H_WSUB_32 | H_WSUB_16 | H_WSUB_8 | H_WSUB_I64 | H_WSUB_I32 if args.len() == 2 => {
            let diff = dag.push(BvNode::Sub(args[0], args[1]));
            match name_hash {
                H_WSUB_8 => Some(dag_mask(dag, diff, 0xFF)),
                H_WSUB_16 => Some(dag_mask(dag, diff, 0xFFFF)),
                H_WSUB_32 | H_WSUB_I32 => Some(dag_mask(dag, diff, 0xFFFF_FFFF)),
                H_WSUB_64 | H_WSUB_I64 => Some(dag_mask(dag, diff, u64::MAX as u128)),
                _ => Some(diff),
            }
        }
        H_WSHL_128 | H_WSHL_64 | H_WSHL_32 | H_WSHL_16 | H_WSHL_8 | H_WSHL_I64 | H_WSHL_I32 if args.len() == 2 => {
            if let Some(sh) = dag.const_val(args[1]) {
                let sh_amt = match name_hash {
                    H_WSHL_128 => (sh & 127) as u32,
                    H_WSHL_64 | H_WSHL_I64 => (sh & 63) as u32,
                    H_WSHL_32 | H_WSHL_I32 => (sh & 31) as u32,
                    H_WSHL_16 => (sh & 15) as u32,
                    _ => (sh & 7) as u32,
                };
                let s = dag.push(BvNode::ShlConst(args[0], sh_amt));
                match name_hash {
                    H_WSHL_8 => Some(dag_mask(dag, s, 0xFF)),
                    H_WSHL_16 => Some(dag_mask(dag, s, 0xFFFF)),
                    H_WSHL_32 | H_WSHL_I32 => Some(dag_mask(dag, s, 0xFFFF_FFFF)),
                    H_WSHL_64 | H_WSHL_I64 => Some(dag_mask(dag, s, u64::MAX as u128)),
                    _ => Some(s),
                }
            } else {
                let bw = match name_hash {
                    H_WSHL_8 => 8u8,
                    H_WSHL_16 => 16,
                    H_WSHL_32 | H_WSHL_I32 => 32,
                    H_WSHL_64 | H_WSHL_I64 => 64,
                    _ => 128,
                };
                Some(dag.push(BvNode::ShlVar(args[0], args[1], bw)))
            }
        }
        H_WSHR_128 | H_WSHR_64 | H_WSHR_32 | H_WSHR_16 | H_WSHR_8 | H_WSHR_I64 | H_WSHR_I32 if args.len() == 2 => {
            if let Some(sh) = dag.const_val(args[1]) {
                let (sh_amt, base) = match name_hash {
                    H_WSHR_128 => ((sh & 127) as u32, args[0]),
                    H_WSHR_64 | H_WSHR_I64 => ((sh & 63) as u32, dag_mask(dag, args[0], u64::MAX as u128)),
                    H_WSHR_32 | H_WSHR_I32 => ((sh & 31) as u32, dag_mask(dag, args[0], 0xFFFF_FFFF)),
                    H_WSHR_16 => ((sh & 15) as u32, dag_mask(dag, args[0], 0xFFFF)),
                    _ => ((sh & 7) as u32, dag_mask(dag, args[0], 0xFF)),
                };
                Some(dag.push(BvNode::ShrConst(base, sh_amt)))
            } else {
                let bw = match name_hash {
                    H_WSHR_8 => 8u8,
                    H_WSHR_16 => 16,
                    H_WSHR_32 | H_WSHR_I32 => 32,
                    H_WSHR_64 | H_WSHR_I64 => 64,
                    _ => 128,
                };
                Some(dag.push(BvNode::ShrVar(args[0], args[1], bw)))
            }
        }
        H_ROTL_128 | H_ROTL_64 | H_ROTL_32 | H_ROTL_16 | H_ROTL_8 if args.len() == 2 => {
            let sh = dag.const_val(args[1])? as u32;
            let bw = match name_hash {
                H_ROTL_8 => 8u8,
                H_ROTL_16 => 16,
                H_ROTL_32 => 32,
                H_ROTL_64 => 64,
                _ => 128,
            };
            Some(dag.push(BvNode::RotL(args[0], bw, sh)))
        }
        H_ROTR_128 | H_ROTR_64 | H_ROTR_32 | H_ROTR_16 | H_ROTR_8 if args.len() == 2 => {
            let sh = dag.const_val(args[1])? as u32;
            let bw = match name_hash {
                H_ROTR_8 => 8u8,
                H_ROTR_16 => 16,
                H_ROTR_32 => 32,
                H_ROTR_64 => 64,
                _ => 128,
            };
            Some(dag.push(BvNode::RotR(args[0], bw, sh)))
        }
        H_EQ_128 | H_EQ_64 | H_EQ_32 | H_EQ_16 | H_EQ_8 | H_EQ_I64 | H_EQ_I32 if args.len() == 2 => {
            Some(dag.push(BvNode::CmpEq(args[0], args[1])))
        }
        H_NE_128 | H_NE_64 | H_NE_32 | H_NE_16 | H_NE_8 | H_NE_I64 | H_NE_I32 if args.len() == 2 => {
            let eq = dag.push(BvNode::CmpEq(args[0], args[1]));
            let z = dag.c(0);
            Some(dag.push(BvNode::CmpEq(eq, z)))
        }
        H_LT_128 | H_LT_64 | H_LT_32 | H_LT_16 | H_LT_8 if args.len() == 2 => {
            Some(dag.push(BvNode::CmpUlt(args[0], args[1])))
        }
        H_LE_128 | H_LE_64 | H_LE_32 | H_LE_16 | H_LE_8 if args.len() == 2 => {
            Some(dag.push(BvNode::CmpUle(args[0], args[1])))
        }
        H_GT_128 | H_GT_64 | H_GT_32 | H_GT_16 | H_GT_8 if args.len() == 2 => {
            Some(dag.push(BvNode::CmpUlt(args[1], args[0])))
        }
        H_GE_128 | H_GE_64 | H_GE_32 | H_GE_16 | H_GE_8 if args.len() == 2 => {
            Some(dag.push(BvNode::CmpUle(args[1], args[0])))
        }
        H_LT_I32 if args.len() == 2 => {
            let a = dag_sign_flip(dag, args[0], 32);
            let b = dag_sign_flip(dag, args[1], 32);
            Some(dag.push(BvNode::CmpUlt(a, b)))
        }
        H_LE_I32 if args.len() == 2 => {
            let a = dag_sign_flip(dag, args[0], 32);
            let b = dag_sign_flip(dag, args[1], 32);
            Some(dag.push(BvNode::CmpUle(a, b)))
        }
        H_GT_I32 if args.len() == 2 => {
            let a = dag_sign_flip(dag, args[1], 32);
            let b = dag_sign_flip(dag, args[0], 32);
            Some(dag.push(BvNode::CmpUlt(a, b)))
        }
        H_GE_I32 if args.len() == 2 => {
            let a = dag_sign_flip(dag, args[1], 32);
            let b = dag_sign_flip(dag, args[0], 32);
            Some(dag.push(BvNode::CmpUle(a, b)))
        }
        H_LT_I64 if args.len() == 2 => {
            let a = dag_sign_flip(dag, args[0], 64);
            let b = dag_sign_flip(dag, args[1], 64);
            Some(dag.push(BvNode::CmpUlt(a, b)))
        }
        H_LE_I64 if args.len() == 2 => {
            let a = dag_sign_flip(dag, args[0], 64);
            let b = dag_sign_flip(dag, args[1], 64);
            Some(dag.push(BvNode::CmpUle(a, b)))
        }
        H_GT_I64 if args.len() == 2 => {
            let a = dag_sign_flip(dag, args[1], 64);
            let b = dag_sign_flip(dag, args[0], 64);
            Some(dag.push(BvNode::CmpUlt(a, b)))
        }
        H_GE_I64 if args.len() == 2 => {
            let a = dag_sign_flip(dag, args[1], 64);
            let b = dag_sign_flip(dag, args[0], 64);
            Some(dag.push(BvNode::CmpUle(a, b)))
        }
        H_U8_TO_U16 | H_U8_TO_U32 | H_U8_TO_U64 | H_U8_TO_U128
        | H_WU128_TO_U8 | H_WU64_TO_U8 | H_WU32_TO_U8 | H_WU16_TO_U8
            if args.len() == 1 =>
        {
            Some(dag_mask(dag, args[0], 0xFF))
        }
        H_U16_TO_U32 | H_U16_TO_U64 | H_U16_TO_U128 | H_WU128_TO_U16 | H_WU64_TO_U16 | H_WU32_TO_U16
            if args.len() == 1 =>
        {
            Some(dag_mask(dag, args[0], 0xFFFF))
        }
        H_U32_TO_U64 | H_U32_TO_U128 | H_WU32_TO_I64 | H_WU128_TO_U32 | H_WU64_TO_U32
        | H_WI32_TO_U32 | H_WU32_TO_I32 | H_WI64_TO_I32 | H_WI64_TO_U32
            if args.len() == 1 =>
        {
            Some(dag_mask(dag, args[0], 0xFFFF_FFFF))
        }
        H_U64_TO_U128 | H_WU128_TO_U64 | H_U128_LO | H_WI64_TO_U64 | H_WU64_TO_I64 if args.len() == 1 => {
            Some(dag_mask(dag, args[0], u64::MAX as u128))
        }
        H_U128_HI if args.len() == 1 => {
            let hi = dag.push(BvNode::ShrConst(args[0], 64));
            Some(dag_mask(dag, hi, u64::MAX as u128))
        }
        H_U128_FROM_PAIR | H_U128_FROM_PARTS if args.len() == 2 => {
            let lo = dag_mask(dag, args[0], u64::MAX as u128);
            let hi_lo = dag_mask(dag, args[1], u64::MAX as u128);
            let hi = dag.push(BvNode::ShlConst(hi_lo, 64));
            Some(dag.push(BvNode::Or(lo, hi)))
        }
        H_I32_TO_I64 if args.len() == 1 => {
            let lo = dag_mask(dag, args[0], 0xFFFF_FFFF);
            let sign = dag_mask(dag, lo, 0x8000_0000);
            let hi_ones = dag.c(0xFFFF_FFFF_0000_0000);
            let neg = dag.push(BvNode::Or(lo, hi_ones));
            Some(dag.push(BvNode::Ite(sign, neg, lo)))
        }
        H_SWAP_U16 if args.len() == 1 => Some(dag.push(BvNode::SwapBytes(args[0], 2))),
        H_SWAP_U32 if args.len() == 1 => Some(dag.push(BvNode::SwapBytes(args[0], 4))),
        H_SWAP_U64 if args.len() == 1 => Some(dag.push(BvNode::SwapBytes(args[0], 8))),
        H_SWAP_U128 if args.len() == 1 => Some(dag.push(BvNode::SwapBytes(args[0], 16))),
        H_SAT_SUB_64 if args.len() == 2 => {
            let a = dag_mask(dag, args[0], u64::MAX as u128);
            let b = dag_mask(dag, args[1], u64::MAX as u128);
            let c = dag.push(BvNode::CmpUlt(a, b));
            let z = dag.c(0);
            let diff = dag.push(BvNode::Sub(a, b));
            let diff_m = dag_mask(dag, diff, u64::MAX as u128);
            Some(dag.push(BvNode::Ite(c, z, diff_m)))
        }
        H_SAT_ADD_64 if args.len() == 2 => {
            let a = dag_mask(dag, args[0], u64::MAX as u128);
            let b = dag_mask(dag, args[1], u64::MAX as u128);
            let sum_raw = dag.push(BvNode::Add(a, b));
            let sum = dag_mask(dag, sum_raw, u64::MAX as u128);
            let c = dag.push(BvNode::CmpUlt(sum, a));
            let mx = dag.c(u64::MAX as u128);
            Some(dag.push(BvNode::Ite(c, mx, sum)))
        }
        H_SAT_SUB_32 if args.len() == 2 => {
            let a = dag_mask(dag, args[0], 0xFFFF_FFFF);
            let b = dag_mask(dag, args[1], 0xFFFF_FFFF);
            let c = dag.push(BvNode::CmpUlt(a, b));
            let z = dag.c(0);
            let diff = dag.push(BvNode::Sub(a, b));
            let diff_m = dag_mask(dag, diff, 0xFFFF_FFFF);
            Some(dag.push(BvNode::Ite(c, z, diff_m)))
        }
        H_SAT_ADD_32 if args.len() == 2 => {
            let a = dag_mask(dag, args[0], 0xFFFF_FFFF);
            let b = dag_mask(dag, args[1], 0xFFFF_FFFF);
            let sum_raw = dag.push(BvNode::Add(a, b));
            let sum = dag_mask(dag, sum_raw, 0xFFFF_FFFF);
            let c = dag.push(BvNode::CmpUlt(sum, a));
            let mx = dag.c(0xFFFF_FFFF);
            Some(dag.push(BvNode::Ite(c, mx, sum)))
        }
        H_MUL_U32_WIDE if args.len() == 2 => {
            let a = dag_mask(dag, args[0], 0xFFFF_FFFF);
            let b = dag_mask(dag, args[1], 0xFFFF_FFFF);
            Some(dag.push(BvNode::Mul(a, b, 64)))
        }
        H_SIMD_U8X16_SPLAT if args.len() == 1 => {
            if let Some(c) = dag.const_val(args[0]) {
                Some(dag.c((c & 0xFF) * 0x0101_0101_0101_0101_0101_0101_0101_0101u128))
            } else {
                let b0 = dag_mask(dag, args[0], 0xFF);
                let mut acc = b0;
                for lane in 1..16u32 {
                    let sh = dag.push(BvNode::ShlConst(b0, lane * 8));
                    acc = dag.push(BvNode::Or(acc, sh));
                }
                Some(acc)
            }
        }
        H_SIMD_U32X4_SPLAT if args.len() == 1 => {
            if let Some(c) = dag.const_val(args[0]) {
                let w = c & 0xFFFF_FFFF;
                Some(dag.c(w | (w << 32) | (w << 64) | (w << 96)))
            } else {
                let w0 = dag_mask(dag, args[0], 0xFFFF_FFFF);
                let mut acc = w0;
                for lane in 1..4u32 {
                    let sh = dag.push(BvNode::ShlConst(w0, lane * 32));
                    acc = dag.push(BvNode::Or(acc, sh));
                }
                Some(acc)
            }
        }
        H_SIMD_U32X4_ROTR if args.len() == 2 => {
            let sh = dag.const_val(args[1])? as u32;
            Some(dag.push(BvNode::LaneRotR32(args[0], sh)))
        }
        H_SIMD_U32X4_ROTL if args.len() == 2 => {
            let sh = dag.const_val(args[1])? as u32;
            Some(dag.push(BvNode::LaneRotR32(args[0], (32 - (sh % 32)) % 32)))
        }
        H_SIMD_U8X16_ADD if args.len() == 2 => Some(dag.push(BvNode::LaneAdd8(args[0], args[1]))),
        H_SIMD_U8X16_CMPGT if args.len() == 2 => Some(dag.push(BvNode::LaneCmpGtU8(args[0], args[1]))),
        H_SIMD_EOR3_128 if args.len() == 3 => {
            let ab = dag.push(BvNode::Xor(args[0], args[1]));
            Some(dag.push(BvNode::Xor(ab, args[2])))
        }
        _ => None,
    }
}

fn bv_ite_val(dag: &mut BvDag, cond: BvId, th: BvVal, el: BvVal) -> Option<BvVal> {
    match (th, el) {
        (BvVal::Scalar(t), BvVal::Scalar(e)) => Some(BvVal::Scalar(dag.push(BvNode::Ite(cond, t, e)))),
        (BvVal::Record(ts), BvVal::Record(es)) if ts.len() == es.len() => {
            let fields = ts
                .into_iter()
                .zip(es)
                .map(|(t, e)| dag.push(BvNode::Ite(cond, t, e)))
                .collect();
            Some(BvVal::Record(fields))
        }
        _ => None,
    }
}

/// Inline a real shipped `CoreSlab` function body directly into `BvDag` with separate
const MAX_BV_CALL_DEPTH: u32 = 4_096;
const MAX_BV_NODE_DEPTH: u32 = 65_536;

/// `call_depth` (max 4,096 nested calls) and `node_depth` (max 65,536 AST/Core nodes)!
fn inline_core_to_bv(
    dag: &mut BvDag,
    tokens: &CpuTokenSlab,
    hdr: &HeaderIndex,
    core: &CoreSlab,
    def_to_fn: &[u32],
    ty_env: &BvTypeEnv,
    fn_idx: usize,
    arg_vals: &[BvVal],
    merkle_hash: &mut u64,
    needs_u128: &mut bool,
    call_depth: u32,
) -> Option<BvVal> {
    if call_depth > MAX_BV_CALL_DEPTH || fn_idx >= core.fns.len() {
        return None;
    }
    let f = core.fns[fn_idx];
    *merkle_hash = (*merkle_hash ^ f.name_hash).wrapping_mul(1099511628211);
    let mut locals: Vec<Option<BvVal>> = vec![None; (f.local_count as usize).max(arg_vals.len()).max(8)];
    for (i, a) in arg_vals.iter().enumerate() {
        if i < locals.len() {
            locals[i] = Some(a.clone());
        }
    }
    lower_core_node_to_bv(
        dag, tokens, hdr, core, def_to_fn, ty_env, &mut locals, f.root_core,
        merkle_hash, needs_u128, call_depth, 0,
    )
}

fn lower_core_node_to_bv(
    dag: &mut BvDag,
    tokens: &CpuTokenSlab,
    hdr: &HeaderIndex,
    core: &CoreSlab,
    def_to_fn: &[u32],
    ty_env: &BvTypeEnv,
    locals: &mut Vec<Option<BvVal>>,
    node: u32,
    merkle_hash: &mut u64,
    needs_u128: &mut bool,
    call_depth: u32,
    node_depth: u32,
) -> Option<BvVal> {
    assert!(
        node_depth <= MAX_BV_NODE_DEPTH,
        "stage4 bv_lower: lower_core_node_to_bv depth exceeded {MAX_BV_NODE_DEPTH} (cyclic CoreSlab)"
    );
    if node == NO_CORE || (node as usize) >= core.tag.len() {
        return None;
    }
    let idx = node as usize;
    let tag = core.tag[idx];
    let aux = core.aux[idx];
    let a = core.data_a[idx];
    let b = core.data_b[idx];
    *merkle_hash = (*merkle_hash ^ ((tag as u64) << 16 | aux as u64)).wrapping_mul(1099511628211);

    match tag {
        CORE_LIT_INT | CORE_LIT_CHAR => {
            let v = (((b as u64) << 32) | (a as u64)) as u128;
            *merkle_hash = (*merkle_hash ^ (v as u64)).wrapping_mul(1099511628211);
            Some(BvVal::Scalar(dag.c(v)))
        }
        CORE_LOCAL => locals.get(a as usize)?.clone(),
        CORE_UNIT => Some(BvVal::Scalar(dag.c(0))),
        CORE_CTOR => Some(BvVal::Scalar(dag.c(a as u128))),
        CORE_NEG => {
            let inner = lower_core_node_to_bv(
                dag, tokens, hdr, core, def_to_fn, ty_env, locals, a, merkle_hash, needs_u128, call_depth, node_depth + 1,
            )?
            .as_scalar()?;
            let z = dag.c(0);
            Some(BvVal::Scalar(dag.push(BvNode::Sub(z, inner))))
        }
        CORE_PRIMOP => {
            let l = lower_core_node_to_bv(
                dag, tokens, hdr, core, def_to_fn, ty_env, locals, a, merkle_hash, needs_u128, call_depth, node_depth + 1,
            )?
            .as_scalar()?;
            let r = lower_core_node_to_bv(
                dag, tokens, hdr, core, def_to_fn, ty_env, locals, b, merkle_hash, needs_u128, call_depth, node_depth + 1,
            )?
            .as_scalar()?;
            let id = match aux {
                PRIM_ADD => dag.push(BvNode::Add(l, r)),
                PRIM_SUB => dag.push(BvNode::Sub(l, r)),
                PRIM_EQ => dag.push(BvNode::CmpEq(l, r)),
                PRIM_NEQ => {
                    let eq = dag.push(BvNode::CmpEq(l, r));
                    let z = dag.c(0);
                    dag.push(BvNode::CmpEq(eq, z))
                }
                PRIM_LT => dag.push(BvNode::CmpUlt(l, r)),
                PRIM_LE => dag.push(BvNode::CmpUle(l, r)),
                PRIM_GT => dag.push(BvNode::CmpUlt(r, l)),
                PRIM_GE => dag.push(BvNode::CmpUle(r, l)),
                PRIM_AND => dag.push(BvNode::And(l, r)),
                PRIM_OR => dag.push(BvNode::Or(l, r)),
                _ => return None,
            };
            Some(BvVal::Scalar(id))
        }
        CORE_LET => {
            // Flatten sequential `let` chains iteratively so deeply nested `let` blocks never blow the stack!
            let mut cur_node = node;
            let mut let_hops = 0usize;
            loop {
                let ci = cur_node as usize;
                if cur_node == NO_CORE || ci >= core.tag.len() || core.tag[ci] != CORE_LET {
                    return lower_core_node_to_bv(
                        dag, tokens, hdr, core, def_to_fn, ty_env, locals, cur_node,
                        merkle_hash, needs_u128, call_depth, node_depth + 1,
                    );
                }
                assert!(
                    let_hops < MAX_BV_NODE_DEPTH as usize,
                    "stage4 bv_lower: CORE_LET chain exceeded {MAX_BV_NODE_DEPTH} bindings"
                );
                let la = core.data_a[ci];
                let lb = core.data_b[ci];
                let laux = core.aux[ci];
                let v = lower_core_node_to_bv(
                    dag, tokens, hdr, core, def_to_fn, ty_env, locals, la,
                    merkle_hash, needs_u128, call_depth, node_depth + 1,
                )?;
                let slot = laux as usize;
                if slot >= locals.len() {
                    locals.resize(slot + 1, None);
                }
                locals[slot] = Some(v);
                cur_node = lb;
                let_hops += 1;
            }
        }
        CORE_IF => {
            let es = a as usize;
            if es + 3 > core.extra.len() {
                return None;
            }
            let cond = lower_core_node_to_bv(
                dag, tokens, hdr, core, def_to_fn, ty_env, locals, core.extra[es],
                merkle_hash, needs_u128, call_depth, node_depth + 1,
            )?
            .as_scalar()?;
            let th = lower_core_node_to_bv(
                dag, tokens, hdr, core, def_to_fn, ty_env, locals, core.extra[es + 1],
                merkle_hash, needs_u128, call_depth, node_depth + 1,
            )?;
            let el = lower_core_node_to_bv(
                dag, tokens, hdr, core, def_to_fn, ty_env, locals, core.extra[es + 2],
                merkle_hash, needs_u128, call_depth, node_depth + 1,
            )?;
            bv_ite_val(dag, cond, th, el)
        }
        CORE_RECORD | CORE_TUPLE => {
            let es = a as usize;
            let el = b as usize;
            if es + el > core.extra.len() {
                return None;
            }
            let mut fields = Vec::with_capacity(el);
            for k in 0..el {
                let fv = lower_core_node_to_bv(
                    dag, tokens, hdr, core, def_to_fn, ty_env, locals, core.extra[es + k],
                    merkle_hash, needs_u128, call_depth, node_depth + 1,
                )?
                .as_scalar()?;
                fields.push(fv);
            }
            Some(BvVal::Record(fields))
        }
        CORE_PROJ => {
            let base = lower_core_node_to_bv(
                dag, tokens, hdr, core, def_to_fn, ty_env, locals, a, merkle_hash, needs_u128, call_depth, node_depth + 1,
            )?;
            if let BvVal::Record(fields) = base {
                let fi = *ty_env.field_indices.get(&b)?;
                fields.get(fi).copied().map(BvVal::Scalar)
            } else {
                None
            }
        }
        CORE_CASE => {
            let es = a as usize;
            let el = b as usize;
            if el < 2 || es + el > core.extra.len() {
                return None;
            }
            let scrut = lower_core_node_to_bv(
                dag, tokens, hdr, core, def_to_fn, ty_env, locals, core.extra[es],
                merkle_hash, needs_u128, call_depth, node_depth + 1,
            )?
            .as_scalar()?;
            let mut arms: Vec<(Option<u128>, BvVal)> = Vec::with_capacity(el - 1);
            for k in 1..el {
                let alt = core.extra[es + k] as usize;
                if alt >= core.tag.len() || core.tag[alt] != CORE_ALT {
                    return None;
                }
                let ptag = core.data_a[alt];
                let rhs_n = core.data_b[alt];
                let rhs_v = lower_core_node_to_bv(
                    dag, tokens, hdr, core, def_to_fn, ty_env, locals, rhs_n,
                    merkle_hash, needs_u128, call_depth, node_depth + 1,
                )?;
                let pat_val = if ptag == H_WILD as u32 {
                    None
                } else if let Some(&v) = ty_env.pat_int_map.get(&ptag) {
                    Some(v)
                } else if k + 1 == el {
                    None
                } else {
                    return None;
                };
                arms.push((pat_val, rhs_v));
            }
            let mut acc = arms.pop()?.1;
            for (pat_opt, arm_val) in arms.into_iter().rev() {
                if let Some(pv) = pat_opt {
                    let pc = dag.c(pv);
                    let cond = dag.push(BvNode::CmpEq(scrut, pc));
                    acc = bv_ite_val(dag, cond, arm_val, acc)?;
                } else {
                    acc = arm_val;
                }
            }
            Some(acc)
        }
        CORE_APP => {
            let mut spine = Vec::with_capacity(6);
            let mut cur = node;
            let mut hops = 0usize;
            while (cur as usize) < core.tag.len() && core.tag[cur as usize] == CORE_APP {
                assert!(
                    hops < MAX_BV_NODE_DEPTH as usize,
                    "stage4 bv_lower: CORE_APP spine exceeded {MAX_BV_NODE_DEPTH} hops"
                );
                spine.push(core.data_b[cur as usize]);
                cur = core.data_a[cur as usize];
                hops += 1;
            }
            spine.reverse();
            if spine.len() == 1
                && (spine[0] as usize) < core.tag.len()
                && core.tag[spine[0] as usize] == CORE_RECORD
            {
                return lower_core_node_to_bv(
                    dag, tokens, hdr, core, def_to_fn, ty_env, locals, spine[0],
                    merkle_hash, needs_u128, call_depth, node_depth + 1,
                );
            }
            if (cur as usize) < core.tag.len() && core.tag[cur as usize] == CORE_CTOR {
                let mut fields = Vec::with_capacity(spine.len());
                for &arg_n in &spine {
                    fields.push(
                        lower_core_node_to_bv(
                            dag, tokens, hdr, core, def_to_fn, ty_env, locals, arg_n,
                            merkle_hash, needs_u128, call_depth, node_depth + 1,
                        )?
                        .as_scalar()?,
                    );
                }
                return Some(BvVal::Record(fields));
            }
            if (cur as usize) < core.tag.len() && core.tag[cur as usize] == CORE_GLOBAL {
                let mut lowered_args = Vec::with_capacity(spine.len());
                for &arg_n in &spine {
                    lowered_args.push(lower_core_node_to_bv(
                        dag, tokens, hdr, core, def_to_fn, ty_env, locals, arg_n,
                        merkle_hash, needs_u128, call_depth, node_depth + 1,
                    )?);
                }
                let target_def = core.data_a[cur as usize];
                if target_def == u32::MAX {
                    let tok_i = core.data_b[cur as usize] as usize;
                    if tok_i < tokens.hash.len() {
                        let scalars: Option<Vec<BvId>> = lowered_args.iter().map(|v| v.as_scalar()).collect();
                        return apply_bv_prim(dag, tokens.hash[tok_i], &scalars?, needs_u128).map(BvVal::Scalar);
                    }
                    return None;
                }
                if (target_def as usize) >= hdr.defs.len() {
                    return None;
                }
                let dname = hdr.defs[target_def as usize].name_hash;
                if let Some(scalars) = lowered_args.iter().map(|v| v.as_scalar()).collect::<Option<Vec<_>>>() {
                    if let Some(prim) = apply_bv_prim(dag, dname, &scalars, needs_u128) {
                        return Some(BvVal::Scalar(prim));
                    }
                }
                if ty_env.record_fields.contains_key(&dname) {
                    let scalars: Option<Vec<BvId>> = lowered_args.iter().map(|v| v.as_scalar()).collect();
                    return Some(BvVal::Record(scalars?));
                }
                let target_fi = *def_to_fn.get(target_def as usize)?;
                if target_fi != u32::MAX {
                    return inline_core_to_bv(
                        dag, tokens, hdr, core, def_to_fn, ty_env, target_fi as usize,
                        &lowered_args, merkle_hash, needs_u128, call_depth + 1,
                    );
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
                return inline_core_to_bv(
                    dag, tokens, hdr, core, def_to_fn, ty_env, target_fi as usize,
                    &[], merkle_hash, needs_u128, call_depth + 1,
                );
            }
            None
        }
        _ => None,
    }
}

fn lower_tokens_to_bv(
    dag: &mut BvDag,
    slab: &SourceSlab,
    tokens: &CpuTokenSlab,
    hdr: &HeaderIndex,
    core: &CoreSlab,
    def_to_fn: &[u32],
    ty_env: &BvTypeEnv,
    mod_id: u32,
    s: usize,
    e: usize,
    param_bindings: &[(u64, BvVal)],
    merkle_hash: &mut u64,
    needs_u128: &mut bool,
    depth: u32,
) -> Option<BvVal> {
    assert!(
        depth <= MAX_BV_NODE_DEPTH,
        "stage4 bv_lower: lower_tokens_to_bv depth exceeded {MAX_BV_NODE_DEPTH}"
    );
    if s >= e || e > tokens.kind.len() {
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

    let mut parts: Vec<(usize, usize)> = Vec::with_capacity(6);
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
            if v > u64::MAX as u128 {
                *needs_u128 = true;
            }
            *merkle_hash = (*merkle_hash ^ (v as u64)).wrapping_mul(1099511628211);
            return Some(BvVal::Scalar(dag.c(v)));
        }
        if h == H_TRUE {
            return Some(BvVal::Scalar(dag.c(1)));
        }
        if h == H_FALSE {
            return Some(BvVal::Scalar(dag.c(0)));
        }
        if let Some((_, val)) = param_bindings.iter().find(|(ph, _)| *ph == h) {
            return Some(val.clone());
        }
        let did = hdr.mod_tables[mod_id as usize]
            .get(h)
            .or_else(|| hdr.global_syms.get(h))?;
        let fi = *def_to_fn.get(did as usize)?;
        if fi != u32::MAX {
            return inline_core_to_bv(
                dag, tokens, hdr, core, def_to_fn, ty_env, fi as usize, &[], merkle_hash, needs_u128, 0,
            );
        }
        return None;
    }

    if parts.len() == 3 && (tokens.hash[parts[1].0] == H_AND_OP || tokens.hash[parts[1].0] == H_OR_OP) {
        let lv = lower_tokens_to_bv(
            dag, slab, tokens, hdr, core, def_to_fn, ty_env, mod_id, parts[0].0, parts[0].1,
            param_bindings, merkle_hash, needs_u128, depth + 1,
        )?
        .as_scalar()?;
        let rv = lower_tokens_to_bv(
            dag, slab, tokens, hdr, core, def_to_fn, ty_env, mod_id, parts[2].0, parts[2].1,
            param_bindings, merkle_hash, needs_u128, depth + 1,
        )?
        .as_scalar()?;
        let id = if tokens.hash[parts[1].0] == H_AND_OP {
            dag.push(BvNode::And(lv, rv))
        } else {
            dag.push(BvNode::Or(lv, rv))
        };
        return Some(BvVal::Scalar(id));
    }

    let head_idx = parts[0].0;
    let head_h = tokens.hash[head_idx];
    let mut arg_vals = Vec::with_capacity(parts.len() - 1);
    for &(as0, ae0) in &parts[1..] {
        arg_vals.push(lower_tokens_to_bv(
            dag, slab, tokens, hdr, core, def_to_fn, ty_env, mod_id, as0, ae0,
            param_bindings, merkle_hash, needs_u128, depth + 1,
        )?);
    }
    if let Some(scalars) = arg_vals.iter().map(|v| v.as_scalar()).collect::<Option<Vec<_>>>() {
        if let Some(prim) = apply_bv_prim(dag, head_h, &scalars, needs_u128) {
            return Some(BvVal::Scalar(prim));
        }
    }
    if arg_vals.len() == 1 {
        if let BvVal::Record(ref fields) = arg_vals[0] {
            if let Some(&fi) = ty_env.field_indices.get(&(head_h as u32)) {
                if let Some(&fv) = fields.get(fi) {
                    return Some(BvVal::Scalar(fv));
                }
            }
        }
    }
    let did = hdr.mod_tables[mod_id as usize]
        .get(head_h)
        .or_else(|| hdr.global_syms.get(head_h))?;
    let fi = *def_to_fn.get(did as usize)?;
    if fi != u32::MAX {
        return inline_core_to_bv(
            dag, tokens, hdr, core, def_to_fn, ty_env, fi as usize, &arg_vals, merkle_hash, needs_u128, 0,
        );
    }
    None
}

fn eq_vals_to_pred(lhs: BvVal, rhs: BvVal) -> Option<BvDagPred> {
    match (lhs, rhs) {
        (BvVal::Scalar(a), BvVal::Scalar(b)) => Some(BvDagPred::Eq(a, b)),
        (BvVal::Record(as_), BvVal::Record(bs)) if as_.len() == bs.len() && !as_.is_empty() => {
            let mut it = as_.into_iter().zip(bs);
            let (a0, b0) = it.next()?;
            let mut acc = BvDagPred::Eq(a0, b0);
            for (ai, bi) in it {
                acc = BvDagPred::And(Box::new(acc), Box::new(BvDagPred::Eq(ai, bi)));
            }
            Some(acc)
        }
        _ => None,
    }
}

fn lower_goal_to_pred(
    dag: &mut BvDag,
    slab: &SourceSlab,
    tokens: &CpuTokenSlab,
    hdr: &HeaderIndex,
    core: &CoreSlab,
    def_to_fn: &[u32],
    ty_env: &BvTypeEnv,
    mod_id: u32,
    s: usize,
    e: usize,
    param_bindings: &[(u64, BvVal)],
    merkle_hash: &mut u64,
    needs_u128: &mut bool,
) -> Option<BvDagPred> {
    if s >= e || e > tokens.kind.len() {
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
    let mut d = 0i32;
    for p in l..r {
        if (tokens.flags[p] & FLAG_OPEN_DELIM) != 0 { d += 1; }
        else if (tokens.flags[p] & FLAG_CLOSE_DELIM) != 0 && d > 0 { d -= 1; }
        else if d == 0 && tokens.hash[p] == H_AND_OP {
            let a = lower_goal_to_pred(
                dag, slab, tokens, hdr, core, def_to_fn, ty_env, mod_id, l, p, param_bindings, merkle_hash, needs_u128,
            )?;
            let b = lower_goal_to_pred(
                dag, slab, tokens, hdr, core, def_to_fn, ty_env, mod_id, p + 1, r, param_bindings, merkle_hash, needs_u128,
            )?;
            return Some(BvDagPred::And(Box::new(a), Box::new(b)));
        }
    }
    d = 0;
    for p in l..r {
        if (tokens.flags[p] & FLAG_OPEN_DELIM) != 0 { d += 1; }
        else if (tokens.flags[p] & FLAG_CLOSE_DELIM) != 0 && d > 0 { d -= 1; }
        else if d == 0 && tokens.hash[p] == H_EQ_OP {
            let lhs = lower_tokens_to_bv(
                dag, slab, tokens, hdr, core, def_to_fn, ty_env, mod_id, l, p, param_bindings, merkle_hash, needs_u128, 0,
            )?;
            let rhs = lower_tokens_to_bv(
                dag, slab, tokens, hdr, core, def_to_fn, ty_env, mod_id, p + 1, r, param_bindings, merkle_hash, needs_u128, 0,
            )?;
            return eq_vals_to_pred(lhs, rhs);
        }
    }
    if tokens.hash[l] == H_EQ_CON {
        let mut p = l + 1;
        let mut parts = Vec::with_capacity(2);
        while p < r && parts.len() < 2 {
            let st = p;
            if (tokens.flags[p] & FLAG_OPEN_DELIM) != 0 {
                let mut dd = 0i32;
                while p < r {
                    if (tokens.flags[p] & FLAG_OPEN_DELIM) != 0 { dd += 1; }
                    else if (tokens.flags[p] & FLAG_CLOSE_DELIM) != 0 { dd -= 1; if dd == 0 { p += 1; break; } }
                    p += 1;
                }
            } else {
                p += 1;
            }
            parts.push((st, p));
        }
        if parts.len() == 2 && p == r {
            let lhs = lower_tokens_to_bv(
                dag, slab, tokens, hdr, core, def_to_fn, ty_env, mod_id, parts[0].0, parts[0].1,
                param_bindings, merkle_hash, needs_u128, 0,
            )?;
            let rhs = lower_tokens_to_bv(
                dag, slab, tokens, hdr, core, def_to_fn, ty_env, mod_id, parts[1].0, parts[1].1,
                param_bindings, merkle_hash, needs_u128, 0,
            )?;
            return eq_vals_to_pred(lhs, rhs);
        }
    }
    None
}

pub struct LoweredBvObligation {
    pub dag: BvDag,
    pub width: usize,
    pub var_widths: Vec<usize>,
    pub pred: BvDagPred,
    pub merkle_hash: u64,
}

pub fn lower_proof_to_bv_obligation(
    slab: &SourceSlab,
    tokens: &CpuTokenSlab,
    hdr: &HeaderIndex,
    core: &CoreSlab,
    def_to_fn: &[u32],
    ty_env: &BvTypeEnv,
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

    let mut dag = BvDag::new();
    let mut param_bindings: Vec<(u64, BvVal)> = Vec::with_capacity(8);
    let mut var_widths: Vec<usize> = Vec::with_capacity(16);
    let mut hyps: Vec<BvDagPred> = Vec::new();
    let mut needs_u128 = false;
    let mut merkle_hash = 14695981039346656037u64;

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
                if start + 3 < close && tokens.kind[start + 1] == TOK_VAR && tokens.kind[start + 2] == TOK_COLON {
                    let vname = tokens.hash[start + 1];
                    let ty_start = start + 3;
                    let ty_end = close - 1;
                    let ty_h = tokens.hash[ty_start];
                    if ty_start + 1 == ty_end {
                        if let Some(pw) = scalar_type_width(ty_h).or_else(|| ty_env.scalar_aliases.get(&ty_h).copied()) {
                            if pw == 128 {
                                needs_u128 = true;
                            }
                            let vi = var_widths.len();
                            assert!(
                                vi < u16::MAX as usize,
                                "stage4 bv_lower: proof variable count exceeded u16::MAX"
                            );
                            var_widths.push(pw);
                            let vid = dag.push(BvNode::Var(vi as u16));
                            param_bindings.push((vname, BvVal::Scalar(vid)));
                            p += 1;
                            continue;
                        } else if let Some(field_ws) = ty_env.record_fields.get(&ty_h) {
                            assert!(
                                var_widths.len() + field_ws.len() <= u16::MAX as usize,
                                "stage4 bv_lower: proof record field variables exceeded u16::MAX"
                            );
                            let mut fvars = Vec::with_capacity(field_ws.len());
                            for &fw in field_ws {
                                if fw == 128 {
                                    needs_u128 = true;
                                }
                                let vi = var_widths.len();
                                var_widths.push(fw);
                                fvars.push(dag.push(BvNode::Var(vi as u16)));
                            }
                            param_bindings.push((vname, BvVal::Record(fvars)));
                            p += 1;
                            continue;
                        }
                    }
                    let hp = lower_goal_to_pred(
                        &mut dag, slab, tokens, hdr, core, def_to_fn, ty_env, mod_id, ty_start, ty_end,
                        &param_bindings, &mut merkle_hash, &mut needs_u128,
                    )?;
                    hyps.push(hp);
                    p += 1;
                    continue;
                } else {
                    return None;
                }
            } else {
                p = start;
                break;
            }
        }
        break;
    }

    let mut goal = lower_goal_to_pred(
        &mut dag, slab, tokens, hdr, core, def_to_fn, ty_env, mod_id, p, e,
        &param_bindings, &mut merkle_hash, &mut needs_u128,
    )?;
    for h in hyps.into_iter().rev() {
        goal = BvDagPred::Implies(Box::new(h), Box::new(goal));
    }
    let width = if needs_u128 { 128 } else { 64 };
    merkle_hash = (merkle_hash ^ (width as u64)).wrapping_mul(1099511628211);
    Some(LoweredBvObligation {
        dag,
        width,
        var_widths,
        pred: goal,
        merkle_hash,
    })
}

// ── Span-Free Content-Addressed Merkle Proof Cache ──────────────────────────

static PROOF_CACHE: OnceLock<Mutex<HashSet<u64>>> = OnceLock::new();

fn proof_cache_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join(".cache/cinch-stage4/proof-receipts-v2.bin"))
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

pub fn verify_live_bv_proof(
    slab: &SourceSlab,
    tokens: &CpuTokenSlab,
    hdr: &HeaderIndex,
    core: &CoreSlab,
    def_to_fn: &[u32],
    ty_env: &BvTypeEnv,
    mod_id: u32,
    s: usize,
    e: usize,
) -> (LiveBvStatus, u64) {
    let dbg = std::env::var("CINCH_DEBUG_BV").map(|v| v == "1").unwrap_or(false);
    let proof_name = || -> String {
        if s + 1 < e && s + 1 < tokens.off.len() {
            let o = tokens.off[s + 1] as usize;
            let l = tokens.len[s + 1] as usize;
            let bs = slab.bytes.as_slice();
            if o + l <= bs.len() {
                return String::from_utf8_lossy(&bs[o..o + l]).into_owned();
            }
        }
        format!("mod{mod_id}@{s}")
    };
    let Some(ob) = lower_proof_to_bv_obligation(slab, tokens, hdr, core, def_to_fn, ty_env, mod_id, s, e) else {
        if dbg {
            eprintln!("[BV-MISS lower] {}", proof_name());
        }
        return (LiveBvStatus::Unsupported, 0);
    };
    if proof_cache_contains(ob.merkle_hash) {
        return (LiveBvStatus::CacheHit, ob.merkle_hash);
    }
    let t_p = std::time::Instant::now();
    match prove_bv_dag(&ob.dag, ob.width, &ob.var_widths, &ob.pred) {
        Ok(()) => {
            if dbg {
                let ms = t_p.elapsed().as_secs_f64() * 1000.0;
                if ms >= 0.5 {
                    eprintln!("[BV-SLOW] {:6.2} ms  {} (w={} vars={} nodes={})", ms, proof_name(), ob.width, ob.var_widths.len(), ob.dag.nodes.len());
                }
            }
            (LiveBvStatus::ProvedLive, ob.merkle_hash)
        }
        Err(cex) => {
            if cex.is_empty() {
                if dbg {
                    eprintln!("[BV-MISS budget] {} (w={} vars={} nodes={})", proof_name(), ob.width, ob.var_widths.len(), ob.dag.nodes.len());
                }
                (LiveBvStatus::Unsupported, ob.merkle_hash)
            } else {
                if dbg {
                    eprintln!("[BV-CEX] {} -> {:?}", proof_name(), cex);
                }
                (LiveBvStatus::Counterexample(cex), ob.merkle_hash)
            }
        }
    }
}
