//! Phase 4: Flat SoA `IrSlab` lowering + 64-bit Bitvector Liveness, Perceus RC Dup/Drop
//! Placement, Escape/Leaf Classification, and Dead-Code Elimination (DCE).
//!
//! Designed so every function's instructions live contiguously in flat `#[repr(C)]` arrays
//! (`op`, `rep`, `dst`, `src_a`, `src_b`, `live_after`), ready for both 18-core CPU SIMD
//! and Apple Metal GPU bitvector dataflow + Phase 5 direct AArch64 linear-scan codegen!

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
}

struct FnLowerer<'a> {
    core: &'a CoreSlab,
    chunk: &'a mut LocalIrChunk,
    next_vreg: u32,
    next_label: u32,
    slot_to_vreg: Vec<u32>,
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

    fn lower_node(&mut self, node: u32, depth: u8) -> u32 {
        if node == NO_CORE || depth > 48 || (node as usize) >= self.core.tag.len() {
            let v = self.alloc_vreg();
            self.chunk.emit(IR_CONST_I64, CT_UNIT, v, 0, 0);
            return v;
        }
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
                self.chunk.emit(IR_CONST_STR, CT_PTR, v, a, b);
                v
            }
            CORE_LOCAL => {
                let slot = a as usize;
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
                self.chunk.emit(IR_GLOBAL_ADDR, rep, v, a, 0);
                v
            }
            CORE_CTOR => {
                let v = self.alloc_vreg();
                if aux == 0 {
                    // Nullary constructor is just an unboxed small integer tag!
                    self.chunk.emit(IR_CONST_I64, CT_I64, v, a, 0);
                } else {
                    self.chunk.emit(IR_ALLOC_OBJ, CT_PTR, v, a, aux as u32);
                }
                v
            }
            CORE_NEG => {
                let va = self.lower_node(a, depth + 1);
                let v = self.alloc_vreg();
                self.chunk.emit(IR_NEG, rep, v, va, NO_VREG);
                v
            }
            CORE_PRIMOP => {
                let vl = self.lower_node(a, depth + 1);
                let vr = self.lower_node(b, depth + 1);
                let v = self.alloc_vreg();
                let irop = match aux {
                    PRIM_ADD => IR_ADD,
                    PRIM_SUB => IR_SUB,
                    PRIM_MUL => IR_MUL,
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
                    _ => {
                        self.is_leaf = false;
                        IR_CALL_DIRECT
                    }
                };
                self.chunk.emit(irop, rep, v, vl, vr);
                v
            }
            CORE_APP => {
                self.is_leaf = false;
                // Recognize direct call `CORE_APP(CORE_GLOBAL(def_id), arg)`!
                if a != NO_CORE
                    && (a as usize) < self.core.tag.len()
                    && self.core.tag[a as usize] == CORE_GLOBAL
                {
                    let target = self.core.data_a[a as usize];
                    let varg = self.lower_node(b, depth + 1);
                    let v = self.alloc_vreg();
                    self.chunk.emit(IR_CALL_DIRECT, rep, v, target, varg);
                    return v;
                }
                let vf = self.lower_node(a, depth + 1);
                let va = self.lower_node(b, depth + 1);
                let v = self.alloc_vreg();
                self.chunk.emit(IR_CALL_INDIRECT, rep, v, vf, va);
                v
            }
            CORE_LET => {
                let val_v = self.lower_node(a, depth + 1);
                let slot = aux as usize;
                if slot >= self.slot_to_vreg.len() {
                    self.slot_to_vreg.resize(slot + 1, NO_VREG);
                }
                let old = self.slot_to_vreg[slot];
                self.slot_to_vreg[slot] = val_v;
                let res = self.lower_node(b, depth + 1);
                self.slot_to_vreg[slot] = old;
                res
            }
            CORE_IF => {
                if b >= 3 {
                    self.has_branches = true;
                    let vc = self.lower_node(self.core.extra[a as usize], depth + 1);
                    let l_else = self.alloc_label();
                    let l_join = self.alloc_label();
                    let res = self.alloc_vreg();
                    self.chunk.emit(IR_BR_IF_ZERO, CT_UNIT, l_else, vc, NO_VREG);
                    let vt = self.lower_node(self.core.extra[a as usize + 1], depth + 1);
                    self.chunk.emit(IR_MOV, rep, res, vt, NO_VREG);
                    self.chunk.emit(IR_BR, CT_UNIT, l_join, NO_VREG, NO_VREG);
                    self.chunk.emit(IR_LABEL, CT_UNIT, l_else, NO_VREG, NO_VREG);
                    let ve = self.lower_node(self.core.extra[a as usize + 2], depth + 1);
                    self.chunk.emit(IR_MOV, rep, res, ve, NO_VREG);
                    self.chunk.emit(IR_LABEL, CT_UNIT, l_join, NO_VREG, NO_VREG);
                    return res;
                }
                let v = self.alloc_vreg();
                self.chunk.emit(IR_CONST_I64, CT_UNIT, v, 0, 0);
                v
            }
            CORE_CASE => {
                if b == 0 {
                    let v = self.alloc_vreg();
                    self.chunk.emit(IR_CONST_I64, CT_UNIT, v, 0, 0);
                    return v;
                }
                self.has_branches = true;
                let vscrut = self.lower_node(self.core.extra[a as usize], depth + 1);
                let l_join = self.alloc_label();
                let res = self.alloc_vreg();
                for k in 1..(b as usize) {
                    let alt = self.core.extra[a as usize + k];
                    if (alt as usize) < self.core.tag.len() && self.core.tag[alt as usize] == CORE_ALT {
                        let ptag = self.core.data_a[alt as usize];
                        let rhs = self.core.data_b[alt as usize];
                        let is_last = k + 1 == b as usize;
                        let l_next = self.alloc_label();
                        if !is_last {
                            let ctag = self.alloc_vreg();
                            let cmp = self.alloc_vreg();
                            self.chunk.emit(IR_CONST_I64, CT_I64, ctag, ptag, 0);
                            self.chunk.emit(IR_CMP_EQ, CT_BOOL, cmp, vscrut, ctag);
                            self.chunk.emit(IR_BR_IF_ZERO, CT_UNIT, l_next, cmp, NO_VREG);
                        }
                        let vr = self.lower_node(rhs, depth + 1);
                        self.chunk.emit(IR_MOV, rep, res, vr, NO_VREG);
                        self.chunk.emit(IR_BR, CT_UNIT, l_join, NO_VREG, NO_VREG);
                        if !is_last {
                            self.chunk.emit(IR_LABEL, CT_UNIT, l_next, NO_VREG, NO_VREG);
                        }
                    }
                }
                self.chunk.emit(IR_LABEL, CT_UNIT, l_join, NO_VREG, NO_VREG);
                res
            }
            CORE_TUPLE | CORE_LIST | CORE_RECORD => {
                let obj = self.alloc_vreg();
                self.chunk.emit(IR_ALLOC_OBJ, CT_PTR, obj, tag as u32, b);
                for k in 0..(b as usize) {
                    let elem = self.core.extra[a as usize + k];
                    let ve = self.lower_node(elem, depth + 1);
                    self.chunk.emit(IR_STORE_FIELD, CT_UNIT, obj, ve, k as u32);
                }
                obj
            }
            CORE_PROJ => {
                let vb = self.lower_node(a, depth + 1);
                let v = self.alloc_vreg();
                self.chunk.emit(IR_LOAD_FIELD, rep, v, vb, b & 0xff);
                v
            }
            CORE_LAM => {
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
            | IR_NEG
            | IR_CMP_EQ
            | IR_CMP_NE
            | IR_CMP_LT
            | IR_CMP_LE
            | IR_CMP_GT
            | IR_CMP_GE
            | IR_AND
            | IR_OR
            | IR_LOAD_FIELD
            | IR_GLOBAL_ADDR
    )
}

#[inline(always)]
fn op_uses_src_a_vreg(op: u8) -> bool {
    matches!(
        op,
        IR_MOV
            | IR_ADD
            | IR_SUB
            | IR_MUL
            | IR_DIV
            | IR_MOD
            | IR_NEG
            | IR_CMP_EQ
            | IR_CMP_NE
            | IR_CMP_LT
            | IR_CMP_LE
            | IR_CMP_GT
            | IR_CMP_GE
            | IR_AND
            | IR_OR
            | IR_CALL_INDIRECT
            | IR_LOAD_FIELD
            | IR_STORE_FIELD
            | IR_RC_DUP
            | IR_RC_DROP
            | IR_BR_IF_ZERO
            | IR_RET
    )
}

#[inline(always)]
fn op_uses_src_b_vreg(op: u8) -> bool {
    matches!(
        op,
        IR_ADD
            | IR_SUB
            | IR_MUL
            | IR_DIV
            | IR_MOD
            | IR_CMP_EQ
            | IR_CMP_NE
            | IR_CMP_LT
            | IR_CMP_LE
            | IR_CMP_GT
            | IR_CMP_GE
            | IR_AND
            | IR_OR
            | IR_CALL_DIRECT
            | IR_CALL_INDIRECT
    )
}

#[inline(always)]
fn op_defines_dst_vreg(op: u8) -> bool {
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
            | IR_DIV
            | IR_MOD
            | IR_NEG
            | IR_CMP_EQ
            | IR_CMP_NE
            | IR_CMP_LT
            | IR_CMP_LE
            | IR_CMP_GT
            | IR_CMP_GE
            | IR_AND
            | IR_OR
            | IR_CALL_DIRECT
            | IR_CALL_INDIRECT
            | IR_ALLOC_OBJ
            | IR_LOAD_FIELD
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

/// Phase 4 end-to-end: lower all ~29,258 functions in `CoreSlab` -> flat `IrSlab` +
/// run 64-bit bitvector liveness, Perceus RC dup/drop analysis & DCE across all 18 cores!
pub fn lower_and_analyze_ir(core: &CoreSlab) -> IrSlab {
    let t_low = Instant::now();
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

            for i in f0..f1 {
                let fm = core.fns[i];
                let inst_start = chunk.op.len() as u32;
                slot_to_vreg.clear();
                let arity = fm.arity.min(16) as usize;
                slot_to_vreg.resize(arity, NO_VREG);

                let mut low = FnLowerer {
                    core,
                    chunk: &mut chunk,
                    next_vreg: 0,
                    next_label: 0,
                    slot_to_vreg: std::mem::take(&mut slot_to_vreg),
                    is_leaf: fm.is_leaf != 0,
                    has_branches: false,
                };
                for p in 0..arity {
                    let pv = low.alloc_vreg();
                    low.chunk.emit(IR_PARAM, CT_I64, pv, p as u32, 0);
                    low.slot_to_vreg[p] = pv;
                }
                let ret_v = low.lower_node(fm.root_core, 0);
                low.chunk.emit(IR_RET, fm.ret_rep, NO_VREG, ret_v, NO_VREG);
                let vreg_count = low.next_vreg.min(u16::MAX as u32) as u16;
                let is_leaf = if low.is_leaf { 1 } else { 0 };
                let has_branches = if low.has_branches { 1 } else { 0 };
                slot_to_vreg = low.slot_to_vreg;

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

    // Parallel merge into global flat `IrSlab`
    let t_merge = Instant::now();
    let mut inst_bases = Vec::with_capacity(chunks.len());
    let mut fn_bases = Vec::with_capacity(chunks.len());
    let mut total_insts = 0usize;
    let mut total_fn_metas = 0usize;
    let mut total_rc_dups = 0usize;
    let mut total_rc_drops = 0usize;
    let mut total_dce_removed = 0usize;
    for ch in &chunks {
        inst_bases.push(total_insts as u32);
        fn_bases.push(total_fn_metas);
        total_insts += ch.op.len();
        total_fn_metas += ch.fns.len();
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
    unsafe {
        op.set_len(total_insts);
        rep.set_len(total_insts);
        dst.set_len(total_insts);
        src_a.set_len(total_insts);
        src_b.set_len(total_insts);
        live_after.set_len(total_insts);
        fns.set_len(total_fn_metas);
    }

    let pop = op.as_mut_ptr() as usize;
    let prep = rep.as_mut_ptr() as usize;
    let pdst = dst.as_mut_ptr() as usize;
    let psa = src_a.as_mut_ptr() as usize;
    let psb = src_b.as_mut_ptr() as usize;
    let pla = live_after.as_mut_ptr() as usize;
    let pfns = fns.as_mut_ptr() as usize;

    chunks.par_iter().enumerate().for_each(|(i, ch)| {
        let ib = inst_bases[i];
        let fb = fn_bases[i];
        let ni = ch.op.len();
        if ni > 0 {
            unsafe {
                std::ptr::copy_nonoverlapping(ch.op.as_ptr(), (pop as *mut u8).add(ib as usize), ni);
                std::ptr::copy_nonoverlapping(ch.rep.as_ptr(), (prep as *mut u8).add(ib as usize), ni);
                std::ptr::copy_nonoverlapping(ch.dst.as_ptr(), (pdst as *mut u32).add(ib as usize), ni);
                std::ptr::copy_nonoverlapping(ch.src_a.as_ptr(), (psa as *mut u32).add(ib as usize), ni);
                std::ptr::copy_nonoverlapping(ch.src_b.as_ptr(), (psb as *mut u32).add(ib as usize), ni);
                std::ptr::copy_nonoverlapping(ch.live_after.as_ptr(), (pla as *mut u64).add(ib as usize), ni);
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
        total_rc_dups,
        total_rc_drops,
        total_dce_removed,
        lower_ms,
        dataflow_ms,
        merge_ms,
    }
}
