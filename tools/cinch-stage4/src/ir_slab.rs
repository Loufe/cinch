//! Phase 4: Flat SoA `IrSlab` lowering + 64-bit Bitvector Liveness, Perceus RC Dup/Drop
//! Placement, Escape/Leaf Classification, and Dead-Code Elimination (DCE).
//!
//! Designed so every function's instructions live contiguously in flat `#[repr(C)]` arrays
//! (`op`, `rep`, `dst`, `src_a`, `src_b`, `live_after`), ready for both 18-core CPU SIMD
//! and Apple Metal GPU bitvector dataflow + Phase 5 direct AArch64 linear-scan codegen!

mod byte_literals;

use crate::core_slab::*;
use crate::type_slab::*;
use rayon::prelude::*;
use std::time::Instant;

pub const NO_VREG: u32 = u32::MAX;

// ── Flat 3-address SSA-like IR opcodes ──────────────────────────────────────
pub const IR_NOP: u8 = 0;
pub const IR_CONST_I64: u8 = 1;    // dst = vreg, src_a = lo, src_b = hi
pub const IR_CONST_F64: u8 = 2;    // dst = vreg, src_a = lo, src_b = hi
pub const IR_CONST_STR: u8 = 3;    // dst = vreg, src_a = src_off, src_b = src_len
pub const IR_PARAM: u8 = 4;        // dst = vreg, src_a = param_idx
pub const IR_MOV: u8 = 5;          // dst = vreg, src_a = src_vreg
pub const IR_ADD: u8 = 6;          // dst = src_a + src_b
pub const IR_SUB: u8 = 7;
pub const IR_MUL: u8 = 8;
pub const IR_UMULH: u8 = 55;
pub const IR_ASHR: u8 = 56;        // dst = (i64)src_a >> src_b
pub const IR_DIV: u8 = 9;
pub const IR_MOD: u8 = 10;
pub const IR_NEG: u8 = 11;         // dst = -src_a
pub const IR_CMP_EQ: u8 = 12;
pub const IR_CMP_NE: u8 = 13;
pub const IR_CMP_LT: u8 = 14;
pub const IR_CMP_LE: u8 = 15;
pub const IR_CMP_GT: u8 = 16;
pub const IR_CMP_GE: u8 = 17;
pub const IR_AND: u8 = 18;
pub const IR_OR: u8 = 19;
pub const IR_CALL_DIRECT: u8 = 20; // dst = vreg, src_a = target_def_id, src_b = arg_vreg (or NO_VREG)
pub const IR_CALL_INDIRECT: u8 = 21; // dst = vreg, src_a = fn_vreg, src_b = arg_vreg
pub const IR_ALLOC_OBJ: u8 = 22;   // dst = vreg, src_a = tag, src_b = nfields
pub const IR_LOAD_RAW: u8 = 57;    // src_a = address, src_b = width in bits
pub const IR_LOAD_FIELD: u8 = 23;  // dst = vreg, src_a = obj_vreg, src_b = field_idx
pub const IR_STORE_FIELD: u8 = 24; // dst = obj_vreg, src_a = val_vreg, src_b = field_idx
pub const IR_RC_DUP: u8 = 25;      // dst = NO_VREG, src_a = ptr_vreg
pub const IR_RC_DROP: u8 = 26;     // dst = NO_VREG, src_a = ptr_vreg
pub const IR_BR: u8 = 27;          // dst = label_id
pub const IR_BR_IF_ZERO: u8 = 28;  // dst = label_id, src_a = cond_vreg
pub const IR_LABEL: u8 = 29;       // dst = label_id
pub const IR_RET: u8 = 30;         // src_a = ret_vreg (or NO_VREG for unit)
pub const IR_GLOBAL_ADDR: u8 = 31; // dst = vreg, src_a = def_id
pub const IR_LOAD_TAG: u8 = 32;    // dst = vreg, src_a = obj_ptr_vreg
pub const IR_ALLOC_CLOSURE: u8 = 33;// dst = vreg, src_a = target_def_id, src_b = env_count
pub const IR_CALL_EXTERN: u8 = 34; // dst = vreg, src_a = extern_sym_id, src_b = arg_vreg
pub const IR_PERFORM: u8 = 35;     // dst = vreg, src_a = eff_op_id, src_b = arg_vreg
pub const IR_PUSH_HANDLER: u8 = 36;// dst = prompt_id, src_a = eff_id, src_b = handler_fn
pub const IR_POP_HANDLER: u8 = 37; // dst = NO_VREG, src_a = prompt_id
pub const IR_ARG: u8 = 38;         // dst = arg_idx, src_a = val_vreg, src_b = NO_VREG
pub const IR_BIT_AND: u8 = 39;     // dst = src_a & src_b
pub const IR_BIT_OR: u8 = 40;      // dst = src_a | src_b
pub const IR_BIT_XOR: u8 = 41;     // dst = src_a ^ src_b
pub const IR_SHL: u8 = 42;         // dst = src_a << src_b
pub const IR_SHR: u8 = 43;         // dst = src_a >> src_b (logical unsigned)
pub const IR_CMP_ULT: u8 = 44;     // dst = (u64)src_a < (u64)src_b
pub const IR_CMP_ULE: u8 = 45;     // dst = (u64)src_a <= (u64)src_b
pub const IR_CMP_UGT: u8 = 46;     // dst = (u64)src_a > (u64)src_b
pub const IR_CMP_UGE: u8 = 47;     // dst = (u64)src_a >= (u64)src_b
pub const IR_UDIV: u8 = 48;        // dst = (u64)src_a / (u64)src_b
pub const IR_UMOD: u8 = 49;        // dst = (u64)src_a % (u64)src_b
pub const IR_NOT: u8 = 50;         // dst = (src_a == 0) ? 1 : 0
pub const IR_BNOT: u8 = 51;        // dst = ~src_a
pub const IR_CALL_RT: u8 = 52;     // dst = vreg, src_a = rt_id, src_b = argc (args via IR_ARG)
pub const IR_CALL_DIRECT_N: u8 = 53;   // dst = vreg, src_a = target_def_id, src_b = argc (args via IR_ARG)
pub const IR_CALL_INDIRECT_N: u8 = 54; // dst = vreg, src_a = clos_vreg, src_b = argc (args via IR_ARG)

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct IrFnMeta {
    pub def_id: u32,
    pub mod_id: u32,
    pub name_tok: u32,
    pub name_hash: u64,
    pub inst_start: u32,
    pub inst_len: u32,
    pub vreg_count: u16,
    pub arity: u16,
    pub ret_rep: u8,
    pub max_live_regs: u8,
    pub is_leaf: u8,
    pub has_branches: u8,
    pub rc_dups: u16,
    pub rc_drops: u16,
    pub dce_removed: u16,
}

pub struct IrSlab {
    pub op: Vec<u8>,
    pub rep: Vec<u8>,
    pub dst: Vec<u32>,
    pub src_a: Vec<u32>,
    pub src_b: Vec<u32>,
    pub live_after: Vec<u64>,
    pub fns: Vec<IrFnMeta>,
    /// Contiguous `.rodata` string literal pool (`[len: u64, utf8..., 0]`, 8-byte aligned).
    pub rodata: Vec<u8>,
    pub total_rc_dups: usize,
    pub total_rc_drops: usize,
    pub total_dce_removed: usize,
    pub lower_ms: f64,
    pub dataflow_ms: f64,
    pub merge_ms: f64,
}

struct LocalIrChunk {
    op: Vec<u8>,
    rep: Vec<u8>,
    dst: Vec<u32>,
    src_a: Vec<u32>,
    src_b: Vec<u32>,
    live_after: Vec<u64>,
    fns: Vec<IrFnMeta>,
    rodata: Vec<u8>,
    rc_dups: usize,
    rc_drops: usize,
    dce_removed: usize,
}

impl LocalIrChunk {
    fn with_capacity(insts: usize, fns: usize) -> Self {
        Self {
            op: Vec::with_capacity(insts),
            rep: Vec::with_capacity(insts),
            dst: Vec::with_capacity(insts),
            src_a: Vec::with_capacity(insts),
            src_b: Vec::with_capacity(insts),
            live_after: Vec::with_capacity(insts),
            fns: Vec::with_capacity(fns),
            rodata: Vec::new(),
            rc_dups: 0,
            rc_drops: 0,
            dce_removed: 0,
        }
    }

    #[inline(always)]
    fn emit(&mut self, op: u8, rep: u8, dst: u32, src_a: u32, src_b: u32) {
        self.op.push(op);
        self.rep.push(rep);
        self.dst.push(dst);
        self.src_a.push(src_a);
        self.src_b.push(src_b);
        self.live_after.push(0);
    }

    /// Intern an escaped Cinch string token slice (`"..."`) into `self.rodata` as
    /// 8-byte aligned `[byte_len: u64, decoded_bytes..., 0]`, returning `(rodata_off, byte_len)`.
    fn intern_str_literal(&mut self, raw: &[u8]) -> (u32, u32) {
        while (self.rodata.len() & 7) != 0 {
            self.rodata.push(0);
        }
        let off = self.rodata.len() as u32;
        let inner = if raw.len() >= 2 && raw[0] == b'"' && raw[raw.len() - 1] == b'"' {
            &raw[1..raw.len() - 1]
        } else {
            raw
        };
        let len_pos = self.rodata.len();
        self.rodata.extend_from_slice(&0u64.to_le_bytes());
        let start = self.rodata.len();
        let mut i = 0usize;
        while i < inner.len() {
            if inner[i] == b'\\' && i + 1 < inner.len() {
                if let Some((ch, used)) = crate::check::decode_escape(&inner[i..]) {
                    self.rodata.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
                    i += used;
                } else {
                    self.rodata.push(inner[i + 1]);
                    i += 2;
                }
            } else {
                self.rodata.push(inner[i]);
                i += 1;
            }
        }
        let byte_len = (self.rodata.len() - start) as u64;
        self.rodata[len_pos..len_pos + 8].copy_from_slice(&byte_len.to_le_bytes());
        self.rodata.push(0); // NUL terminator for C interop!
        while (self.rodata.len() & 7) != 0 {
            self.rodata.push(0);
        }
        (off, byte_len as u32)
    }
}

// Keep checked pair loads in two registers until they escape. The
// standalone functions still use the ordinary ABI for indirect calls.
#[derive(Clone, Copy)]
enum PairOp {
    Checked(u32),
    Field(usize),
}

fn pair_ops(core: &CoreSlab) -> Vec<Option<PairOp>> {
    let mut ops = Vec::new();
    for f in &core.fns {
        let root = f.root_core as usize;
        let op = match core.tag.get(root) {
            Some(&CORE_PROJ) if f.arity == 1 && core.data_b[root] < 2 => {
                let base = core.data_a[root] as usize;
                if core.tag[base] != CORE_LOCAL || core.data_a[base] != 0 { continue; }
                PairOp::Field(core.data_b[root] as usize)
            }
            Some(&CORE_IF) if f.arity == 2 && core.data_b[root] == 3 => {
                let base = core.data_a[root] as usize;
                let pair = core.extra[base + 1] as usize;
                let fail = core.extra[base + 2] as usize;
                if core.tag[pair] != CORE_TUPLE || core.data_b[pair] != 2
                    || core.tag[fail] != CORE_INTRINSIC || core.aux[fail] != crate::runtime_abi::RT_TRAP {
                    continue;
                }
                PairOp::Checked(core.data_a[root])
            }
            _ => continue,
        };
        let id = f.def_id as usize;
        if id >= ops.len() { ops.resize(id + 1, None); }
        ops[id] = Some(op);
    }
    ops
}

struct FnLowerer<'a> {
    pair_ops: &'a [Option<PairOp>],
    pairs: Vec<(u32, [u32; 2])>,
    core: &'a CoreSlab,
    src: &'a [u8],
    chunk: &'a mut LocalIrChunk,
    fn_def_id: u32,
    fn_arity: usize,
    next_vreg: u32,
    next_label: u32,
    slot_to_vreg: Vec<u32>,
    scratch_u32: Vec<u32>,
    let_saved: Vec<(usize, u32)>,
    is_leaf: bool,
    has_branches: bool,
}

impl<'a> FnLowerer<'a> {
    #[inline(always)]
    fn alloc_vreg(&mut self) -> u32 {
        let v = self.next_vreg;
        self.next_vreg += 1;
        v
    }

    #[inline(always)]
    fn alloc_label(&mut self) -> u32 {
        let l = self.next_label;
        self.next_label += 1;
        l
    }

    fn cons_cell(&mut self, head: u32, tail: u32) -> u32 {
        self.is_leaf = false;
        let cell = self.alloc_vreg();
        self.chunk.emit(IR_ALLOC_OBJ, CT_PTR, cell, LIST_CONS_TAG, 2);
        self.chunk.emit(IR_STORE_FIELD, CT_UNIT, cell, head, 0);
        self.chunk.emit(IR_STORE_FIELD, CT_UNIT, cell, tail, 1);
        cell
    }

    // Evaluate every operand before assigning call locations. Nested calls
    // reuse the same scratch vector and may overwrite outgoing arguments.
    fn emit_args(&mut self, base: usize, first: u32) {
        for (i, &v) in self.scratch_u32[base..].iter().enumerate() {
            self.chunk.emit(IR_ARG, CT_I64, first + i as u32, v, NO_VREG);
        }
    }

    fn pair_local(&self, node: usize) -> Option<[u32; 2]> {
        if self.pairs.is_empty() || self.core.tag[node] != CORE_LOCAL { return None; }
        let v = *self.slot_to_vreg.get(self.core.data_a[node] as usize)?;
        self.pairs.iter().rev().find(|p| p.0 == v).map(|p| p.1)
    }

    fn checked_pair(&mut self, node: usize, depth: u32) -> Option<u32> {
        let c = self.core;
        if c.tag.get(node) != Some(&CORE_APP) { return None; }
        let app = c.data_a[node] as usize;
        if c.tag.get(app) != Some(&CORE_APP) { return None; }
        let head = c.data_a[app] as usize;
        if c.tag.get(head) != Some(&CORE_GLOBAL) { return None; }
        let PairOp::Checked(base) = (*self.pair_ops.get(c.data_a[head] as usize)?)? else { return None };
        let args = [self.lower_node(c.data_b[app], depth, false), self.lower_node(c.data_b[node], depth, false)];
        // Evaluate both arguments before entering the wrapper's local scope.
        let old_len = self.slot_to_vreg.len();
        if old_len < 2 { self.slot_to_vreg.resize(2, NO_VREG); }
        let old = [self.slot_to_vreg[0], self.slot_to_vreg[1]];
        self.slot_to_vreg[..2].copy_from_slice(&args);
        let branches = &c.extra[base as usize..][..3];
        let valid = self.lower_node(branches[0], depth, false);
        let ok = self.alloc_label();
        self.has_branches = true;
        let fail = self.alloc_label();
        self.chunk.emit(IR_BR_IF_ZERO, CT_UNIT, fail, valid, NO_VREG);
        self.chunk.emit(IR_BR, CT_UNIT, ok, NO_VREG, NO_VREG);
        self.chunk.emit(IR_LABEL, CT_UNIT, fail, NO_VREG, NO_VREG);
        self.lower_node(branches[2], depth, false);
        self.chunk.emit(IR_LABEL, CT_UNIT, ok, NO_VREG, NO_VREG);
        let fields = c.data_a[branches[1] as usize] as usize;
        let lo = self.lower_node(c.extra[fields], depth, false);
        let hi = self.lower_node(c.extra[fields + 1], depth, false);
        self.slot_to_vreg[..2].copy_from_slice(&old);
        self.slot_to_vreg.truncate(old_len);
        let id = self.alloc_vreg();
        self.pairs.push((id, [lo, hi]));
        Some(id)
    }

    fn lower_node(&mut self, node: u32, depth: u32, in_tail: bool) -> u32 {
        if node == NO_CORE || (node as usize) >= self.core.tag.len() {
            let v = self.alloc_vreg();
            self.chunk.emit(IR_CONST_I64, CT_UNIT, v, 0, 0);
            return v;
        }
        assert!(
            depth <= 1_000_000,
            "stage4 ir_slab: Core lowering recursion exceeded 1,000,000 frames (cycle in CoreSlab node {node})"
        );
        let idx = node as usize;
        let tag = self.core.tag[idx];
        let rep = self.core.rep[idx];
        let aux = self.core.aux[idx];
        let a = self.core.data_a[idx];
        let b = self.core.data_b[idx];

        match tag {
            CORE_UNIT => {
                let v = self.alloc_vreg();
                self.chunk.emit(IR_CONST_I64, CT_UNIT, v, 0, 0);
                v
            }
            CORE_LIT_INT | CORE_LIT_CHAR => {
                let v = self.alloc_vreg();
                self.chunk.emit(IR_CONST_I64, rep, v, a, b);
                v
            }
            CORE_LIT_FLOAT => {
                let v = self.alloc_vreg();
                self.chunk.emit(IR_CONST_F64, CT_F64, v, a, b);
                v
            }
            CORE_LIT_STR => {
                let v = self.alloc_vreg();
                if !self.src.is_empty() && (a as usize + b as usize) <= self.src.len() {
                    let raw = &self.src[a as usize..a as usize + b as usize];
                    let (roff, rlen) = self.chunk.intern_str_literal(raw);
                    self.chunk.emit(IR_CONST_STR, CT_PTR, v, roff, rlen);
                } else {
                    self.chunk.emit(IR_CONST_STR, CT_PTR, v, a, b);
                }
                v
            }
            CORE_LOCAL => {
                let slot = a as usize;
                if let Some(words) = self.pair_local(idx) {
                    self.is_leaf = false;
                    let obj = self.alloc_vreg();
                    self.chunk.emit(IR_ALLOC_OBJ, CT_PTR, obj, 0, 2);
                    for (i, word) in words.into_iter().enumerate() {
                        self.chunk.emit(IR_STORE_FIELD, CT_UNIT, obj, word, i as u32);
                    }
                    return obj;
                }
                if slot < self.slot_to_vreg.len() && self.slot_to_vreg[slot] != NO_VREG {
                    self.slot_to_vreg[slot]
                } else {
                    let v = self.alloc_vreg();
                    self.chunk.emit(IR_PARAM, rep, v, a, 0);
                    v
                }
            }
            CORE_GLOBAL => {
                let v = self.alloc_vreg();
                if aux == 1 {
                    self.is_leaf = false;
                    self.chunk.emit(IR_CALL_DIRECT_N, rep, v, a, 0);
                } else {
                    self.chunk.emit(IR_GLOBAL_ADDR, rep, v, a, 0);
                }
                v
            }
            CORE_CTOR => {
                let v = self.alloc_vreg();
                if aux == 0 {
                    // Nullary constructor is just an unboxed small integer tag!
                    self.chunk.emit(IR_CONST_I64, CT_I64, v, a, 0);
                } else {
                    self.is_leaf = false;
                    self.chunk.emit(IR_ALLOC_OBJ, CT_PTR, v, a, aux as u32);
                }
                v
            }
            CORE_NEG => {
                let va = self.lower_node(a, depth + 1, false);
                let v = self.alloc_vreg();
                self.chunk.emit(IR_NEG, rep, v, va, NO_VREG);
                v
            }
            CORE_PRIMOP => {
                if aux == PRIM_NOT || aux == PRIM_BNOT {
                    let vl = self.lower_node(a, depth + 1, false);
                    let v = self.alloc_vreg();
                    let irop = if aux == PRIM_NOT { IR_NOT } else { IR_BNOT };
                    self.chunk.emit(irop, rep, v, vl, NO_VREG);
                    return v;
                }
                if aux == PRIM_AND || aux == PRIM_OR {
                    self.has_branches = true;
                    let vl = self.lower_node(a, depth + 1, false);
                    let res = self.alloc_vreg();
                    let l_rhs = self.alloc_label();
                    let l_join = self.alloc_label();
                    if aux == PRIM_AND {
                        // if vl == 0 { res = 0 } else { res = vr }
                        let l_zero = self.alloc_label();
                        self.chunk.emit(IR_BR_IF_ZERO, CT_UNIT, l_zero, vl, NO_VREG);
                        self.chunk.emit(IR_LABEL, CT_UNIT, l_rhs, NO_VREG, NO_VREG);
                        let vr = self.lower_node(b, depth + 1, false);
                        self.chunk.emit(IR_MOV, CT_BOOL, res, vr, NO_VREG);
                        self.chunk.emit(IR_BR, CT_UNIT, l_join, NO_VREG, NO_VREG);
                        self.chunk.emit(IR_LABEL, CT_UNIT, l_zero, NO_VREG, NO_VREG);
                        self.chunk.emit(IR_CONST_I64, CT_BOOL, res, 0, 0);
                        self.chunk.emit(IR_LABEL, CT_UNIT, l_join, NO_VREG, NO_VREG);
                    } else {
                        // if vl == 0 { res = vr } else { res = 1 }
                        self.chunk.emit(IR_BR_IF_ZERO, CT_UNIT, l_rhs, vl, NO_VREG);
                        self.chunk.emit(IR_CONST_I64, CT_BOOL, res, 1, 0);
                        self.chunk.emit(IR_BR, CT_UNIT, l_join, NO_VREG, NO_VREG);
                        self.chunk.emit(IR_LABEL, CT_UNIT, l_rhs, NO_VREG, NO_VREG);
                        let vr = self.lower_node(b, depth + 1, false);
                        self.chunk.emit(IR_MOV, CT_BOOL, res, vr, NO_VREG);
                        self.chunk.emit(IR_LABEL, CT_UNIT, l_join, NO_VREG, NO_VREG);
                    }
                    return res;
                }
                let vl = self.lower_node(a, depth + 1, false);
                if (PRIM_LOAD_U8..=PRIM_LOAD_U64).contains(&aux) {
                    let v = self.alloc_vreg();
                    self.chunk.emit(IR_LOAD_RAW, rep, v, vl, 8 << (aux - PRIM_LOAD_U8));
                    return v;
                }
                let vr = self.lower_node(b, depth + 1, false);
                if aux == PRIM_CONS {
                    return self.cons_cell(vl, vr);
                }
                let v = self.alloc_vreg();
                let irop = match aux {
                    PRIM_ADD => IR_ADD,
                    PRIM_SUB => IR_SUB,
                    PRIM_MUL => IR_MUL,
                    PRIM_UMULH => IR_UMULH,
                    PRIM_DIV => IR_DIV,
                    PRIM_MOD => IR_MOD,
                    PRIM_EQ => IR_CMP_EQ,
                    PRIM_NEQ => IR_CMP_NE,
                    PRIM_LT => IR_CMP_LT,
                    PRIM_LE => IR_CMP_LE,
                    PRIM_GT => IR_CMP_GT,
                    PRIM_GE => IR_CMP_GE,
                    PRIM_AND => IR_AND,
                    PRIM_OR => IR_OR,
                    PRIM_BIT_AND => IR_BIT_AND,
                    PRIM_BIT_OR => IR_BIT_OR,
                    PRIM_BIT_XOR => IR_BIT_XOR,
                    PRIM_SHL => IR_SHL,
                    PRIM_SHR => IR_SHR,
                    PRIM_ASHR => IR_ASHR,
                    PRIM_ULT => IR_CMP_ULT,
                    PRIM_ULE => IR_CMP_ULE,
                    PRIM_UGT => IR_CMP_UGT,
                    PRIM_UGE => IR_CMP_UGE,
                    PRIM_UDIV => IR_UDIV,
                    PRIM_UMOD => IR_UMOD,
                    _ => {
                        self.is_leaf = false;
                        IR_CALL_DIRECT
                    }
                };
                self.chunk.emit(irop, rep, v, vl, vr);
                v
            }
            CORE_INTRINSIC => {
                self.is_leaf = false;
                let argc = b as usize;
                let base = self.scratch_u32.len();
                for k in 0..argc {
                    let arg_node = self.core.extra[a as usize + k];
                    let av = self.lower_node(arg_node, depth + 1, false);
                    self.scratch_u32.push(av);
                }
                self.emit_args(base, 0);
                self.scratch_u32.truncate(base);
                let v = self.alloc_vreg();
                self.chunk.emit(IR_CALL_RT, rep, v, aux as u32, argc as u32);
                v
            }
            CORE_APP => {
                // Flatten multi-argument curried application spine `(((head a0) a1) ... a_{k-1})`!
                // Uses reusable `scratch_u32` (zero heap allocations AND zero fixed cap!).
                let mut head = node;
                let rev_base = self.scratch_u32.len();
                while head != NO_CORE
                    && (head as usize) < self.core.tag.len()
                    && self.core.tag[head as usize] == CORE_APP
                {
                    self.scratch_u32.push(self.core.data_b[head as usize]);
                    head = self.core.data_a[head as usize];
                }
                let argc = self.scratch_u32.len() - rev_base;

                // Case 1: Saturated constructor application `Cons h t`, `Some x`, `Rec a0..aN`!
                if head != NO_CORE
                    && (head as usize) < self.core.tag.len()
                    && self.core.tag[head as usize] == CORE_CTOR
                {
                    let ctor_tag = self.core.data_a[head as usize];
                    let vbase = self.scratch_u32.len();
                    for k in 0..argc {
                        let arg_node = self.scratch_u32[rev_base + argc - 1 - k];
                        let av = self.lower_node(arg_node, depth + 1, false);
                        self.scratch_u32.push(av);
                    }
                    self.is_leaf = false;
                    let obj = self.alloc_vreg();
                    self.chunk.emit(IR_ALLOC_OBJ, CT_PTR, obj, ctor_tag, argc as u32);
                    for k in 0..argc {
                        let av = self.scratch_u32[vbase + k];
                        self.chunk.emit(IR_STORE_FIELD, CT_UNIT, obj, av, k as u32);
                    }
                    self.scratch_u32.truncate(rev_base);
                    return obj;
                }

                // Case 2: Direct top-level call `f a0 a1 ... a_{k-1}` (with self-TCO loop lowering!)
                if head != NO_CORE
                    && (head as usize) < self.core.tag.len()
                    && self.core.tag[head as usize] == CORE_GLOBAL
                {
                    let target = self.core.data_a[head as usize];
                    if argc == 1 && !self.pairs.is_empty() {
                        if let Some(Some(PairOp::Field(field))) = self.pair_ops.get(target as usize) {
                            if let Some(pair) = self.pair_local(self.scratch_u32[rev_base] as usize) {
                                self.scratch_u32.truncate(rev_base);
                                return pair[*field];
                            }
                        }
                    }
                    let vbase = self.scratch_u32.len();
                    for k in 0..argc {
                        let arg_node = self.scratch_u32[rev_base + argc - 1 - k];
                        let av = self.lower_node(arg_node, depth + 1, false);
                        self.scratch_u32.push(av);
                    }

                    // Self-tail-call optimization: O(1) stack tight loop back to `IR_LABEL(0)`!
                    // Copy into fresh temps first so swapped arguments (e.g. `f b a`) never clobber!
                    if in_tail && target == self.fn_def_id && argc == self.fn_arity && argc > 0 && argc <= self.slot_to_vreg.len() {
                        self.has_branches = true;
                        let tbase = self.scratch_u32.len();
                        for k in 0..argc {
                            let tv = self.alloc_vreg();
                            let av = self.scratch_u32[vbase + k];
                            self.chunk.emit(IR_MOV, CT_I64, tv, av, NO_VREG);
                            self.scratch_u32.push(tv);
                        }
                        for k in 0..argc {
                            let pv = self.slot_to_vreg[k];
                            let tv = self.scratch_u32[tbase + k];
                            self.chunk.emit(IR_MOV, CT_I64, pv, tv, NO_VREG);
                        }
                        self.chunk.emit(IR_BR, CT_UNIT, 0, NO_VREG, NO_VREG);
                        self.scratch_u32.truncate(rev_base);
                        return NO_VREG;
                    }

                    self.is_leaf = false;
                    let v = self.alloc_vreg();
                    if argc == 1 {
                        self.chunk.emit(IR_CALL_DIRECT, rep, v, target, self.scratch_u32[vbase]);
                    } else {
                        self.emit_args(vbase, 0);
                        self.chunk.emit(IR_CALL_DIRECT_N, rep, v, target, argc as u32);
                    }
                    self.scratch_u32.truncate(rev_base);
                    // End this arm directly. A join would obscure tail calls
                    // behind result copies and branches in nested matches.
                    if in_tail {
                        self.chunk.emit(IR_RET, rep, NO_VREG, v, NO_VREG);
                        return NO_VREG;
                    }
                    return v;
                }

                // Case 3: Indirect closure call `clos a0 a1 ... a_{k-1}`!
                self.is_leaf = false;
                let vclos = self.lower_node(head, depth + 1, false);
                let vbase = self.scratch_u32.len();
                for k in 0..argc {
                    let arg_node = self.scratch_u32[rev_base + argc - 1 - k];
                    let av = self.lower_node(arg_node, depth + 1, false);
                    self.scratch_u32.push(av);
                }
                let vfn = self.alloc_vreg();
                self.chunk.emit(IR_LOAD_FIELD, CT_PTR, vfn, vclos, 0);
                self.chunk.emit(IR_ARG, CT_PTR, 0, vclos, NO_VREG);
                self.emit_args(vbase, 1);
                self.scratch_u32.truncate(rev_base);
                let v = self.alloc_vreg();
                self.chunk.emit(IR_CALL_INDIRECT_N, rep, v, vfn, (1 + argc) as u32);
                v
            }
            CORE_LET => {
                // Flatten long `let` chains iteratively using reusable `let_saved` (0 allocs!).
                let mut cur = node;
                let saved_base = self.let_saved.len();
                while cur != NO_CORE
                    && (cur as usize) < self.core.tag.len()
                    && self.core.tag[cur as usize] == CORE_LET
                {
                    let ca = self.core.data_a[cur as usize];
                    let cb = self.core.data_b[cur as usize];
                    let cslot = self.core.aux[cur as usize] as usize;
                    let val_v = self.checked_pair(ca as usize, depth + 1)
                        .unwrap_or_else(|| self.lower_node(ca, depth + 1, false));
                    if cslot >= self.slot_to_vreg.len() {
                        self.slot_to_vreg.resize(cslot + 1, NO_VREG);
                    }
                    self.let_saved.push((cslot, self.slot_to_vreg[cslot]));
                    self.slot_to_vreg[cslot] = val_v;
                    cur = cb;
                }
                let res = self.lower_node(cur, depth + 1, in_tail);
                for idx in (saved_base..self.let_saved.len()).rev() {
                    let (cslot, old) = self.let_saved[idx];
                    self.slot_to_vreg[cslot] = old;
                }
                self.let_saved.truncate(saved_base);
                res
            }
            CORE_IF => {
                if b >= 3 {
                    self.has_branches = true;
                    let vc = self.lower_node(self.core.extra[a as usize], depth + 1, false);
                    let l_else = self.alloc_label();
                    let l_join = self.alloc_label();
                    let res = self.alloc_vreg();
                    self.chunk.emit(IR_BR_IF_ZERO, CT_UNIT, l_else, vc, NO_VREG);
                    let vt = self.lower_node(self.core.extra[a as usize + 1], depth + 1, in_tail);
                    if vt != NO_VREG {
                        self.chunk.emit(IR_MOV, rep, res, vt, NO_VREG);
                        self.chunk.emit(IR_BR, CT_UNIT, l_join, NO_VREG, NO_VREG);
                    }
                    self.chunk.emit(IR_LABEL, CT_UNIT, l_else, NO_VREG, NO_VREG);
                    let ve = self.lower_node(self.core.extra[a as usize + 2], depth + 1, in_tail);
                    if ve != NO_VREG {
                        self.chunk.emit(IR_MOV, rep, res, ve, NO_VREG);
                    }
                    self.chunk.emit(IR_LABEL, CT_UNIT, l_join, NO_VREG, NO_VREG);
                    return if vt == NO_VREG && ve == NO_VREG { NO_VREG } else { res };
                }
                let v = self.alloc_vreg();
                self.chunk.emit(IR_CONST_I64, CT_UNIT, v, 0, 0);
                v
            }
            CORE_CTOR_TAG => {
                let value = self.lower_node(a, depth + 1, false);
                let tag = self.alloc_vreg();
                self.chunk.emit(IR_LOAD_TAG, CT_I64, tag, value, NO_VREG);
                tag
            }
            CORE_CASE => {
                if b == 0 {
                    let v = self.alloc_vreg();
                    self.chunk.emit(IR_CONST_I64, CT_UNIT, v, 0, 0);
                    return v;
                }
                self.has_branches = true;
                let vscrut = self.lower_node(self.core.extra[a as usize], depth + 1, false);
                let mut needs_tag = false;
                for k in 1..(b as usize) {
                    let alt = self.core.extra[a as usize + k] as usize;
                    if alt < self.core.tag.len()
                        && self.core.tag[alt] == CORE_ALT
                        && self.core.aux[alt] == ALT_KIND_CTOR
                    {
                        needs_tag = true;
                        break;
                    }
                }
                let vtag = if needs_tag {
                    let vt = self.alloc_vreg();
                    self.chunk.emit(IR_LOAD_TAG, CT_I64, vt, vscrut, NO_VREG);
                    vt
                } else {
                    vscrut
                };

                let l_join = self.alloc_label();
                let res = self.alloc_vreg();
                let mut any_returns = false;
                for k in 1..(b as usize) {
                    let alt = self.core.extra[a as usize + k] as usize;
                    if alt < self.core.tag.len() && matches!(self.core.tag[alt], CORE_ALT | CORE_GUARDED_ALT) {
                        let guarded = self.core.tag[alt] == CORE_GUARDED_ALT;
                        let alt_kind = self.core.aux[alt];
                        let ptag = self.core.data_a[alt];
                        let rhs = self.core.data_b[alt];
                        let is_last = k + 1 == b as usize;
                        let is_wild = alt_kind == ALT_KIND_WILDCARD;
                        let l_next = self.alloc_label();
                        if guarded {
                            let cmp = self.lower_node(ptag, depth + 1, false);
                            self.chunk.emit(IR_BR_IF_ZERO, CT_UNIT, l_next, cmp, NO_VREG);
                        } else if !is_last && !is_wild {
                            let ctag = self.alloc_vreg();
                            let cmp = self.alloc_vreg();
                            let lhs = if alt_kind == ALT_KIND_CTOR { vtag } else { vscrut };
                            self.chunk.emit(IR_CONST_I64, CT_I64, ctag, ptag, 0);
                            self.chunk.emit(IR_CMP_EQ, CT_BOOL, cmp, lhs, ctag);
                            self.chunk.emit(IR_BR_IF_ZERO, CT_UNIT, l_next, cmp, NO_VREG);
                        }
                        let vr = self.lower_node(rhs, depth + 1, in_tail);
                        if vr != NO_VREG {
                            any_returns = true;
                            self.chunk.emit(IR_MOV, rep, res, vr, NO_VREG);
                            self.chunk.emit(IR_BR, CT_UNIT, l_join, NO_VREG, NO_VREG);
                        }
                        if guarded || (!is_last && !is_wild) {
                            self.chunk.emit(IR_LABEL, CT_UNIT, l_next, NO_VREG, NO_VREG);
                            if is_last {
                                let trap = self.alloc_vreg();
                                self.chunk.emit(IR_CALL_RT, CT_UNIT, trap, crate::runtime_abi::RT_TRAP as u32, 0);
                            }
                        }
                        if is_wild {
                            break;
                        }
                    }
                }
                self.chunk.emit(IR_LABEL, CT_UNIT, l_join, NO_VREG, NO_VREG);
                if any_returns { res } else { NO_VREG }
            }
            CORE_BYTES => self.lower_bytes(a, b, depth),
            CORE_TUPLE | CORE_LIST | CORE_RECORD => {
                if tag == CORE_LIST {
                    let mut acc = self.alloc_vreg();
                    self.chunk.emit(IR_CONST_I64, CT_I64, acc, LIST_NIL_TAG, 0);
                    for k in (0..(b as usize)).rev() {
                        let elem = self.core.extra[a as usize + k];
                        let ve = self.lower_node(elem, depth + 1, false);
                        acc = self.cons_cell(ve, acc);
                    }
                    return acc;
                }
                self.is_leaf = false;
                let obj = self.alloc_vreg();
                self.chunk.emit(IR_ALLOC_OBJ, CT_PTR, obj, 0, b);
                for k in 0..(b as usize) {
                    let elem = self.core.extra[a as usize + k];
                    let ve = self.lower_node(elem, depth + 1, false);
                    self.chunk.emit(IR_STORE_FIELD, CT_UNIT, obj, ve, k as u32);
                }
                obj
            }
            CORE_PROJ => {
                let vb = self.lower_node(a, depth + 1, false);
                let v = self.alloc_vreg();
                self.chunk.emit(IR_LOAD_FIELD, rep, v, vb, b);
                v
            }
            CORE_CLOSURE => {
                self.is_leaf = false;
                let ncaps = aux as usize;
                let cbase = self.scratch_u32.len();
                for k in 0..ncaps {
                    let cn = self.core.extra[b as usize + k];
                    let cv = self.lower_node(cn, depth + 1, false);
                    self.scratch_u32.push(cv);
                }
                let vfn = self.alloc_vreg();
                self.chunk.emit(IR_GLOBAL_ADDR, CT_PTR, vfn, a, 0);
                let clos = self.alloc_vreg();
                self.chunk.emit(IR_ALLOC_CLOSURE, CT_CLOSURE, clos, vfn, ncaps as u32);
                for k in 0..ncaps {
                    let cv = self.scratch_u32[cbase + k];
                    self.chunk.emit(IR_STORE_FIELD, CT_UNIT, clos, cv, (2 + k) as u32);
                }
                self.scratch_u32.truncate(cbase);
                clos
            }
            CORE_LAM => {
                self.is_leaf = false;
                let v = self.alloc_vreg();
                self.chunk.emit(IR_ALLOC_OBJ, CT_CLOSURE, v, a, 1);
                v
            }
            _ => {
                let v = self.alloc_vreg();
                self.chunk.emit(IR_CONST_I64, CT_UNIT, v, 0, 0);
                v
            }
        }
    }
}

/// Pure-instruction predicate for Dead-Code Elimination (DCE).
#[inline(always)]
fn is_pure_op(op: u8) -> bool {
    matches!(
        op,
        IR_CONST_I64
            | IR_CONST_F64
            | IR_CONST_STR
            | IR_MOV
            | IR_ADD
            | IR_SUB
            | IR_MUL
            | IR_UMULH
            | IR_NEG
            | IR_CMP_EQ
            | IR_CMP_NE
            | IR_CMP_LT
            | IR_CMP_LE
            | IR_CMP_GT
            | IR_CMP_GE
            | IR_AND
            | IR_OR
            | IR_BIT_AND
            | IR_BIT_OR
            | IR_BIT_XOR
            | IR_SHL
            | IR_SHR
            | IR_ASHR
            | IR_CMP_ULT
            | IR_CMP_ULE
            | IR_CMP_UGT
            | IR_CMP_UGE
            | IR_NOT
            | IR_BNOT
            | IR_LOAD_FIELD
            | IR_LOAD_RAW
            | IR_LOAD_TAG
            | IR_GLOBAL_ADDR
    )
}

#[inline(always)]
pub(crate) fn op_uses_src_a_vreg(op: u8) -> bool {
    matches!(
        op,
        IR_MOV
            | IR_ADD
            | IR_SUB
            | IR_MUL
            | IR_UMULH
            | IR_DIV
            | IR_MOD
            | IR_UDIV
            | IR_UMOD
            | IR_NEG
            | IR_NOT
            | IR_BNOT
            | IR_CMP_EQ
            | IR_CMP_NE
            | IR_CMP_LT
            | IR_CMP_LE
            | IR_CMP_GT
            | IR_CMP_GE
            | IR_CMP_ULT
            | IR_CMP_ULE
            | IR_CMP_UGT
            | IR_CMP_UGE
            | IR_AND
            | IR_OR
            | IR_BIT_AND
            | IR_BIT_OR
            | IR_BIT_XOR
            | IR_SHL
            | IR_SHR
            | IR_ASHR
            | IR_CALL_INDIRECT
            | IR_CALL_INDIRECT_N
            | IR_LOAD_FIELD
            | IR_LOAD_RAW
            | IR_LOAD_TAG
            | IR_ALLOC_CLOSURE
            | IR_STORE_FIELD
            | IR_RC_DUP
            | IR_RC_DROP
            | IR_BR_IF_ZERO
            | IR_RET
            | IR_ARG
    )
}

#[inline(always)]
pub(crate) fn op_uses_src_b_vreg(op: u8) -> bool {
    matches!(
        op,
        IR_ADD
            | IR_SUB
            | IR_MUL
            | IR_UMULH
            | IR_DIV
            | IR_MOD
            | IR_UDIV
            | IR_UMOD
            | IR_CMP_EQ
            | IR_CMP_NE
            | IR_CMP_LT
            | IR_CMP_LE
            | IR_CMP_GT
            | IR_CMP_GE
            | IR_CMP_ULT
            | IR_CMP_ULE
            | IR_CMP_UGT
            | IR_CMP_UGE
            | IR_AND
            | IR_OR
            | IR_BIT_AND
            | IR_BIT_OR
            | IR_BIT_XOR
            | IR_SHL
            | IR_SHR
            | IR_ASHR
            | IR_CALL_DIRECT
            | IR_CALL_EXTERN
            | IR_CALL_INDIRECT
    )
}

#[inline(always)]
pub(crate) fn op_defines_dst_vreg(op: u8) -> bool {
    matches!(
        op,
        IR_CONST_I64
            | IR_CONST_F64
            | IR_CONST_STR
            | IR_PARAM
            | IR_MOV
            | IR_ADD
            | IR_SUB
            | IR_MUL
            | IR_UMULH
            | IR_DIV
            | IR_MOD
            | IR_UDIV
            | IR_UMOD
            | IR_NEG
            | IR_NOT
            | IR_BNOT
            | IR_CMP_EQ
            | IR_CMP_NE
            | IR_CMP_LT
            | IR_CMP_LE
            | IR_CMP_GT
            | IR_CMP_GE
            | IR_CMP_ULT
            | IR_CMP_ULE
            | IR_CMP_UGT
            | IR_CMP_UGE
            | IR_AND
            | IR_OR
            | IR_BIT_AND
            | IR_BIT_OR
            | IR_BIT_XOR
            | IR_SHL
            | IR_SHR
            | IR_ASHR
            | IR_CALL_DIRECT
            | IR_CALL_EXTERN
            | IR_CALL_DIRECT_N
            | IR_CALL_INDIRECT
            | IR_CALL_INDIRECT_N
            | IR_CALL_RT
            | IR_ALLOC_OBJ
            | IR_ALLOC_CLOSURE
            | IR_LOAD_FIELD
            | IR_LOAD_RAW
            | IR_LOAD_TAG
            | IR_GLOBAL_ADDR
    )
}

/// 64-bit bitvector CFG backward fixed-point liveness + sound DCE + Perceus RC analysis!
/// Returns `(max_live_regs, rc_dups, rc_drops, dce_removed)`.
#[inline]
fn run_bitvector_dataflow_fn(
    op: &mut [u8],
    rep: &[u8],
    dst: &[u32],
    src_a: &[u32],
    src_b: &[u32],
    live_after: &mut [u64],
    has_branches: bool,
) -> (u8, u16, u16, u16) {
    let n = op.len();
    if n == 0 {
        return (0, 0, 0, 0);
    }

    // Track which vregs (0..63) hold heap-allocated RC pointers (`CT_PTR` / `CT_CLOSURE`).
    let mut ptr_mask: u64 = 0;
    let mut max_label: usize = 0;
    for i in 0..n {
        let o = op[i];
        if o == IR_LABEL {
            let l = dst[i] as usize;
            if l >= max_label {
                max_label = l + 1;
            }
        } else if op_defines_dst_vreg(o) {
            let d = dst[i];
            if d < 64 && (rep[i] == CT_PTR || rep[i] == CT_CLOSURE) {
                ptr_mask |= 1u64 << d;
            }
        }
    }

    // 1. CFG backward fixed-point liveness (1 pass for branchless fns, 2-4 passes for CFG fns!)
    let mut label_live = [0u64; 64];
    let mut label_live_overflow: Vec<u64> = if max_label > 64 {
        vec![0u64; max_label]
    } else {
        Vec::new()
    };
    let max_iters = if has_branches { 6 } else { 1 };
    for _iter in 0..max_iters {
        let mut changed = false;
        let mut live: u64 = 0;
        for i in (0..n).rev() {
            let o = op[i];
            if o == IR_BR {
                let l = dst[i] as usize;
                live = if l < 64 {
                    label_live[l]
                } else if l < label_live_overflow.len() {
                    label_live_overflow[l]
                } else {
                    0
                };
            } else if o == IR_BR_IF_ZERO {
                let l = dst[i] as usize;
                let tgt = if l < 64 {
                    label_live[l]
                } else if l < label_live_overflow.len() {
                    label_live_overflow[l]
                } else {
                    0
                };
                live |= tgt;
            }
            live_after[i] = live;

            if o == IR_LABEL {
                let l = dst[i] as usize;
                if l < 64 {
                    if (label_live[l] | live) != label_live[l] {
                        label_live[l] |= live;
                        changed = true;
                    }
                } else if l < label_live_overflow.len() {
                    if (label_live_overflow[l] | live) != label_live_overflow[l] {
                        label_live_overflow[l] |= live;
                        changed = true;
                    }
                }
                continue;
            }
            if op_defines_dst_vreg(o) {
                let d = dst[i];
                if d < 64 {
                    live &= !(1u64 << d);
                }
            }
            if op_uses_src_a_vreg(o) {
                let a = src_a[i];
                if a < 64 {
                    live |= 1u64 << a;
                }
            }
            if op_uses_src_b_vreg(o) {
                let b = src_b[i];
                if b < 64 {
                    live |= 1u64 << b;
                }
            }
            if o == IR_STORE_FIELD {
                let d = dst[i];
                if d < 64 {
                    live |= 1u64 << d;
                }
            }
        }
        if !changed {
            break;
        }
    }

    // 2. Final sound DCE + Perceus RC dup/drop placement + max_live_regs using converged `live_after`!
    let mut max_live: u8 = 0;
    let mut rc_dups: u16 = 0;
    let mut rc_drops: u16 = 0;
    let mut dce_removed: u16 = 0;

    for i in (0..n).rev() {
        let o = op[i];
        let live = live_after[i];
        let pop = live.count_ones() as u8;
        if pop > max_live {
            max_live = pop;
        }

        if op_defines_dst_vreg(o) {
            let d = dst[i];
            if d < 64 {
                let bit = 1u64 << d;
                if (live & bit) == 0 {
                    if is_pure_op(o) {
                        op[i] = IR_NOP;
                        dce_removed = dce_removed.saturating_add(1);
                        continue;
                    } else if (ptr_mask & bit) != 0 {
                        rc_drops = rc_drops.saturating_add(1);
                    }
                }
            }
        }

        if op_uses_src_a_vreg(o) {
            let a = src_a[i];
            if a < 64 {
                let bit = 1u64 << a;
                if (ptr_mask & bit) != 0
                    && (live & bit) != 0
                    && matches!(o, IR_STORE_FIELD | IR_CALL_INDIRECT)
                {
                    rc_dups = rc_dups.saturating_add(1);
                }
            }
        }
        if op_uses_src_b_vreg(o) {
            let b = src_b[i];
            if b < 64 {
                let bit = 1u64 << b;
                if (ptr_mask & bit) != 0
                    && (live & bit) != 0
                    && matches!(o, IR_CALL_DIRECT | IR_CALL_INDIRECT)
                {
                    rc_dups = rc_dups.saturating_add(1);
                }
            }
        }
    }

    (max_live, rc_dups, rc_drops, dce_removed)
}

/// Phase 4 end-to-end: lower all functions in `CoreSlab` -> flat `IrSlab` +
/// run 64-bit bitvector liveness, Perceus RC dup/drop analysis & DCE across all cores!
pub fn lower_and_analyze_ir(core: &CoreSlab) -> IrSlab {
    lower_and_analyze_ir_with_src(core, &[])
}

pub fn lower_and_analyze_ir_with_src(core: &CoreSlab, src: &[u8]) -> IrSlab {
    let t_low = Instant::now();
    let pair_ops = pair_ops(core);
    let total_fns = core.fns.len();
    let num_groups = 72usize.min(total_fns.max(1));
    let fns_per_group = (total_fns + num_groups - 1) / num_groups;

    let mut chunks: Vec<LocalIrChunk> = (0..num_groups)
        .into_par_iter()
        .map(|g| {
            let f0 = g * fns_per_group;
            let f1 = ((g + 1) * fns_per_group).min(total_fns);
            if f0 >= f1 {
                return LocalIrChunk::with_capacity(0, 0);
            }
            let mut chunk = LocalIrChunk::with_capacity((f1 - f0) * 16, f1 - f0);
            let mut slot_to_vreg = Vec::with_capacity(32);
            let mut scratch_u32 = Vec::with_capacity(64);
            let mut let_saved = Vec::with_capacity(64);

            for i in f0..f1 {
                let fm = core.fns[i];
                let inst_start = chunk.op.len() as u32;
                slot_to_vreg.clear();
                scratch_u32.clear();
                let_saved.clear();
                let arity = fm.arity as usize;
                slot_to_vreg.resize(arity, NO_VREG);

                let mut low = FnLowerer {
                    pair_ops: &pair_ops,
                    pairs: Vec::new(),
                    core,
                    src,
                    chunk: &mut chunk,
                    fn_def_id: fm.def_id,
                    fn_arity: arity,
                    next_vreg: 0,
                    next_label: 1, // label 0 is reserved for self-TCO loop header!
                    slot_to_vreg: std::mem::take(&mut slot_to_vreg),
                    scratch_u32: std::mem::take(&mut scratch_u32),
                    let_saved: std::mem::take(&mut let_saved),
                    is_leaf: fm.is_leaf != 0,
                    has_branches: false,
                };
                for p in 0..arity {
                    let pv = low.alloc_vreg();
                    low.chunk.emit(IR_PARAM, CT_I64, pv, p as u32, 0);
                    low.slot_to_vreg[p] = pv;
                }
                low.chunk.emit(IR_LABEL, CT_UNIT, 0, NO_VREG, NO_VREG);
                let ret_v = low.lower_node(fm.root_core, 0, true);
                if ret_v != NO_VREG {
                    low.chunk.emit(IR_RET, fm.ret_rep, NO_VREG, ret_v, NO_VREG);
                }
                let vreg_count = low.next_vreg.min(u16::MAX as u32) as u16;
                let is_leaf = if low.is_leaf { 1 } else { 0 };
                let has_branches = if low.has_branches { 1 } else { 0 };
                slot_to_vreg = low.slot_to_vreg;
                scratch_u32 = low.scratch_u32;
                let_saved = low.let_saved;

                let inst_len = (chunk.op.len() as u32) - inst_start;
                chunk.fns.push(IrFnMeta {
                    def_id: fm.def_id,
                    mod_id: fm.mod_id,
                    name_tok: fm.name_tok,
                    name_hash: fm.name_hash,
                    inst_start,
                    inst_len,
                    vreg_count,
                    arity: fm.arity,
                    ret_rep: fm.ret_rep,
                    max_live_regs: 0,
                    is_leaf,
                    has_branches,
                    rc_dups: 0,
                    rc_drops: 0,
                    dce_removed: 0,
                });
            }
            chunk
        })
        .collect();
    let lower_ms = t_low.elapsed().as_secs_f64() * 1000.0;

    // Bitvector dataflow pass (liveness + Perceus RC + DCE) in parallel across all 72 chunks!
    let t_df = Instant::now();
    chunks.par_iter_mut().for_each(|ch| {
        for fm in &mut ch.fns {
            let s = fm.inst_start as usize;
            let e = s + fm.inst_len as usize;
            let (max_live, dups, drops, dce) = run_bitvector_dataflow_fn(
                &mut ch.op[s..e],
                &ch.rep[s..e],
                &ch.dst[s..e],
                &ch.src_a[s..e],
                &ch.src_b[s..e],
                &mut ch.live_after[s..e],
                fm.has_branches != 0,
            );
            fm.max_live_regs = max_live;
            fm.rc_dups = dups;
            fm.rc_drops = drops;
            fm.dce_removed = dce;
            ch.rc_dups += dups as usize;
            ch.rc_drops += drops as usize;
            ch.dce_removed += dce as usize;
        }
    });
    let dataflow_ms = t_df.elapsed().as_secs_f64() * 1000.0;

    // Parallel merge into global flat `IrSlab` (rebasing per-chunk `.rodata` string offsets!)
    let t_merge = Instant::now();
    let mut inst_bases = Vec::with_capacity(chunks.len());
    let mut fn_bases = Vec::with_capacity(chunks.len());
    let mut rodata_bases = Vec::with_capacity(chunks.len());
    let mut total_insts = 0usize;
    let mut total_fn_metas = 0usize;
    let mut total_rodata = 0usize;
    let mut total_rc_dups = 0usize;
    let mut total_rc_drops = 0usize;
    let mut total_dce_removed = 0usize;
    for ch in &chunks {
        inst_bases.push(total_insts as u32);
        fn_bases.push(total_fn_metas);
        rodata_bases.push(total_rodata as u32);
        total_insts += ch.op.len();
        total_fn_metas += ch.fns.len();
        total_rodata += ch.rodata.len();
        total_rc_dups += ch.rc_dups;
        total_rc_drops += ch.rc_drops;
        total_dce_removed += ch.dce_removed;
    }

    let mut op: Vec<u8> = Vec::with_capacity(total_insts);
    let mut rep: Vec<u8> = Vec::with_capacity(total_insts);
    let mut dst: Vec<u32> = Vec::with_capacity(total_insts);
    let mut src_a: Vec<u32> = Vec::with_capacity(total_insts);
    let mut src_b: Vec<u32> = Vec::with_capacity(total_insts);
    let mut live_after: Vec<u64> = Vec::with_capacity(total_insts);
    let mut fns: Vec<IrFnMeta> = Vec::with_capacity(total_fn_metas);
    let mut rodata: Vec<u8> = Vec::with_capacity(total_rodata);
    unsafe {
        op.set_len(total_insts);
        rep.set_len(total_insts);
        dst.set_len(total_insts);
        src_a.set_len(total_insts);
        src_b.set_len(total_insts);
        live_after.set_len(total_insts);
        fns.set_len(total_fn_metas);
        rodata.set_len(total_rodata);
    }

    let pop = op.as_mut_ptr() as usize;
    let prep = rep.as_mut_ptr() as usize;
    let pdst = dst.as_mut_ptr() as usize;
    let psa = src_a.as_mut_ptr() as usize;
    let psb = src_b.as_mut_ptr() as usize;
    let pla = live_after.as_mut_ptr() as usize;
    let pfns = fns.as_mut_ptr() as usize;
    let pro = rodata.as_mut_ptr() as usize;
    let has_src = !src.is_empty();

    chunks.par_iter().enumerate().for_each(|(i, ch)| {
        let ib = inst_bases[i];
        let fb = fn_bases[i];
        let rb = rodata_bases[i];
        let ni = ch.op.len();
        if ni > 0 {
            unsafe {
                std::ptr::copy_nonoverlapping(ch.op.as_ptr(), (pop as *mut u8).add(ib as usize), ni);
                std::ptr::copy_nonoverlapping(ch.rep.as_ptr(), (prep as *mut u8).add(ib as usize), ni);
                std::ptr::copy_nonoverlapping(ch.dst.as_ptr(), (pdst as *mut u32).add(ib as usize), ni);
                std::ptr::copy_nonoverlapping(ch.src_a.as_ptr(), (psa as *mut u32).add(ib as usize), ni);
                std::ptr::copy_nonoverlapping(ch.src_b.as_ptr(), (psb as *mut u32).add(ib as usize), ni);
                std::ptr::copy_nonoverlapping(ch.live_after.as_ptr(), (pla as *mut u64).add(ib as usize), ni);
                if has_src && rb > 0 {
                    let sa_out = (psa as *mut u32).add(ib as usize);
                    for k in 0..ni {
                        if *ch.op.get_unchecked(k) == IR_CONST_STR {
                            *sa_out.add(k) += rb;
                        }
                    }
                }
            }
        }
        if !ch.rodata.is_empty() {
            unsafe {
                std::ptr::copy_nonoverlapping(ch.rodata.as_ptr(), (pro as *mut u8).add(rb as usize), ch.rodata.len());
            }
        }
        let nf = ch.fns.len();
        if nf > 0 {
            unsafe {
                let out = (pfns as *mut IrFnMeta).add(fb);
                for k in 0..nf {
                    let mut m = *ch.fns.get_unchecked(k);
                    m.inst_start += ib;
                    *out.add(k) = m;
                }
            }
        }
    });
    let merge_ms = t_merge.elapsed().as_secs_f64() * 1000.0;

    IrSlab {
        op,
        rep,
        dst,
        src_a,
        src_b,
        live_after,
        fns,
        rodata,
        total_rc_dups,
        total_rc_drops,
        total_dce_removed,
        lower_ms,
        dataflow_ms,
        merge_ms,
    }
}
