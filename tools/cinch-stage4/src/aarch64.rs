//! Phase 5A: 18-Core Direct Apple Silicon AArch64 (ARM64) Dev Backend.
//!
//! Emits real 32-bit ARM64 instruction words directly from flat `IrSlab` across
//! 72 parallel batches into one contiguous `CodeSlab`, resolving all intra-stdlib
//! `bl <imm26>` direct-call relocations in parallel — ZERO LLVM, ZERO Clang!

use crate::ir_slab::*;
use crate::regalloc::{allocate_greedy_aarch64_in_place, RegAllocScratch, VRegLoc};
use crate::runtime_abi::{
    RT_ALLOC_CLOSURE, RT_ALLOC_CTOR, RT_BUF_DATA, RT_BUF_GET_U32, RT_BUF_GET_U64, RT_BUF_GET_U8,
    RT_BUF_LEN, RT_BUF_SET_U32, RT_BUF_SET_U32_BE, RT_BUF_SET_U64, RT_BUF_SET_U8, RT_RC_DROP,
    RT_RC_DUP,
};
use rayon::prelude::*;
use std::time::Instant;

// ── AArch64 register indices ────────────────────────────────────────────────
const X0: u32 = 0;
const X11: u32 = 11;
const X12: u32 = 12;
const X16: u32 = 16; // scratch
const X17: u32 = 17; // large-offset address scratch
const X29: u32 = 29; // FP
const X30: u32 = 30; // LR
const SP: u32 = 31;
const XZR: u32 = 31;

// ── AArch64 32-bit instruction encoders (ARMv8-A A64 ISA) ──────────────────

#[inline(always)]
pub const fn enc_nop() -> u32 {
    0xd503_201f
}

#[inline(always)]
pub const fn enc_ret() -> u32 {
    0xd65f_03c0
}

#[inline(always)]
pub const fn enc_mov_reg(rd: u32, rm: u32) -> u32 {
    // ORR Xd, XZR, Xm
    0xaa00_03e0 | ((rm & 31) << 16) | (rd & 31)
}

#[inline(always)]
pub const fn enc_mov_sp(rd: u32, rn: u32) -> u32 {
    // ADD Xd/SP, Xn/SP, #0
    0x9100_0000 | ((rn & 31) << 5) | (rd & 31)
}

#[inline(always)]
pub const fn enc_movz(rd: u32, imm16: u16, shift: u32) -> u32 {
    let hw = (shift >> 4) & 3;
    0xd280_0000 | (hw << 21) | ((imm16 as u32) << 5) | (rd & 31)
}

#[inline(always)]
pub const fn enc_movn(rd: u32, imm16: u16, shift: u32) -> u32 {
    let hw = (shift >> 4) & 3;
    0x9280_0000 | (hw << 21) | ((imm16 as u32) << 5) | (rd & 31)
}

#[inline(always)]
pub const fn enc_movk(rd: u32, imm16: u16, shift: u32) -> u32 {
    let hw = (shift >> 4) & 3;
    0xf280_0000 | (hw << 21) | ((imm16 as u32) << 5) | (rd & 31)
}

#[inline(always)]
pub const fn enc_add_reg(rd: u32, rn: u32, rm: u32) -> u32 {
    0x8b00_0000 | ((rm & 31) << 16) | ((rn & 31) << 5) | (rd & 31)
}

#[inline(always)]
pub const fn enc_sub_reg(rd: u32, rn: u32, rm: u32) -> u32 {
    0xcb00_0000 | ((rm & 31) << 16) | ((rn & 31) << 5) | (rd & 31)
}

#[inline(always)]
pub const fn enc_add_imm(rd: u32, rn: u32, imm12: u32) -> u32 {
    0x9100_0000 | ((imm12 & 0xfff) << 10) | ((rn & 31) << 5) | (rd & 31)
}

#[inline(always)]
pub const fn enc_sub_imm(rd: u32, rn: u32, imm12: u32) -> u32 {
    0xd100_0000 | ((imm12 & 0xfff) << 10) | ((rn & 31) << 5) | (rd & 31)
}

#[inline(always)]
pub const fn enc_mul(rd: u32, rn: u32, rm: u32) -> u32 {
    // MADD Xd, Xn, Xm, XZR
    0x9b00_7c00 | ((rm & 31) << 16) | ((rn & 31) << 5) | (rd & 31)
}

#[inline(always)]
pub const fn enc_msub(rd: u32, rn: u32, rm: u32, ra: u32) -> u32 {
    0x9b00_8000 | ((rm & 31) << 16) | ((ra & 31) << 10) | ((rn & 31) << 5) | (rd & 31)
}

#[inline(always)]
pub const fn enc_sdiv(rd: u32, rn: u32, rm: u32) -> u32 {
    0x9ac0_0c00 | ((rm & 31) << 16) | ((rn & 31) << 5) | (rd & 31)
}

#[inline(always)]
pub const fn enc_and_reg(rd: u32, rn: u32, rm: u32) -> u32 {
    0x8a00_0000 | ((rm & 31) << 16) | ((rn & 31) << 5) | (rd & 31)
}

#[inline(always)]
pub const fn enc_orr_reg(rd: u32, rn: u32, rm: u32) -> u32 {
    0xaa00_0000 | ((rm & 31) << 16) | ((rn & 31) << 5) | (rd & 31)
}

#[inline(always)]
pub const fn enc_eor_reg(rd: u32, rn: u32, rm: u32) -> u32 {
    0xca00_0000 | ((rm & 31) << 16) | ((rn & 31) << 5) | (rd & 31)
}

#[inline(always)]
pub const fn enc_lslv(rd: u32, rn: u32, rm: u32) -> u32 {
    0x9ac0_2000 | ((rm & 31) << 16) | ((rn & 31) << 5) | (rd & 31)
}

#[inline(always)]
pub const fn enc_asrv(rd: u32, rn: u32, rm: u32) -> u32 {
    0x9ac0_2800 | ((rm & 31) << 16) | ((rn & 31) << 5) | (rd & 31)
}

#[inline(always)]
pub const fn enc_lsrv(rd: u32, rn: u32, rm: u32) -> u32 {
    0x9ac0_2400 | ((rm & 31) << 16) | ((rn & 31) << 5) | (rd & 31)
}

#[inline(always)]
pub const fn enc_udiv(rd: u32, rn: u32, rm: u32) -> u32 {
    0x9ac0_0800 | ((rm & 31) << 16) | ((rn & 31) << 5) | (rd & 31)
}

#[inline(always)]
pub const fn enc_mvn(rd: u32, rm: u32) -> u32 {
    // ORN Xd, XZR, Xm
    0xaa20_03e0 | ((rm & 31) << 16) | (rd & 31)
}

#[inline(always)]
pub const fn enc_and_mask24(rd: u32, rn: u32) -> u32 {
    // AND Xd, Xn, #0xffffff (N=1, immr=0, imms=23)
    0x9240_5c00 | ((rn & 31) << 5) | (rd & 31)
}

#[inline(always)]
pub const fn enc_cmp_reg(rn: u32, rm: u32) -> u32 {
    // SUBS XZR, Xn, Xm
    0xeb00_001f | ((rm & 31) << 16) | ((rn & 31) << 5)
}

#[inline(always)]
pub const fn enc_cmp_imm(rn: u32, imm12: u32) -> u32 {
    // SUBS XZR, Xn, #imm12
    0xf100_001f | ((imm12 & 0xfff) << 10) | ((rn & 31) << 5)
}

#[inline(always)]
pub const fn enc_cmp_imm_lsl12(rn: u32, imm12: u32) -> u32 {
    // SUBS XZR, Xn, #(imm12 << 12) (e.g., #4096 = imm12=1, shift=1)
    0xf140_001f | ((imm12 & 0xfff) << 10) | ((rn & 31) << 5)
}

/// CSET Xd, cond (encoded as CSINC Xd, XZR, XZR, invert(cond))
#[inline(always)]
pub const fn enc_cset(rd: u32, cond: u32) -> u32 {
    let inv = (cond ^ 1) & 0xf;
    0x9a9f_07e0 | (inv << 12) | (rd & 31)
}

pub const COND_EQ: u32 = 0x0;
pub const COND_NE: u32 = 0x1;
pub const COND_HS: u32 = 0x2; // unsigned >=
pub const COND_LO: u32 = 0x3; // unsigned <
pub const COND_HI: u32 = 0x8; // unsigned >
pub const COND_LS: u32 = 0x9; // unsigned <=
pub const COND_GE: u32 = 0xa;
pub const COND_LT: u32 = 0xb;
pub const COND_GT: u32 = 0xc;
pub const COND_LE: u32 = 0xd;

#[inline(always)]
pub const fn enc_b_cond(cond: u32, imm19_words: i32) -> u32 {
    0x5400_0000 | (((imm19_words as u32) & 0x7_ffff) << 5) | (cond & 0xf)
}

#[inline(always)]
pub const fn enc_cbnz(rt: u32, imm19_words: i32) -> u32 {
    0xb500_0000 | (((imm19_words as u32) & 0x7_ffff) << 5) | (rt & 31)
}

#[inline(always)]
pub const fn enc_ldur(rt: u32, rn: u32, simm9: i32) -> u32 {
    0xf840_0000 | (((simm9 as u32) & 0x1ff) << 12) | ((rn & 31) << 5) | (rt & 31)
}

#[inline(always)]
pub const fn enc_stur(rt: u32, rn: u32, simm9: i32) -> u32 {
    0xf800_0000 | (((simm9 as u32) & 0x1ff) << 12) | ((rn & 31) << 5) | (rt & 31)
}

#[inline(always)]
pub const fn enc_ldrb_reg(rt: u32, rn: u32, rm: u32) -> u32 {
    0x3860_6800 | ((rm & 31) << 16) | ((rn & 31) << 5) | (rt & 31)
}

#[inline(always)]
pub const fn enc_strb_reg(rt: u32, rn: u32, rm: u32) -> u32 {
    0x3820_6800 | ((rm & 31) << 16) | ((rn & 31) << 5) | (rt & 31)
}

#[inline(always)]
pub const fn enc_strh_reg(rt: u32, rn: u32, rm: u32) -> u32 {
    0x7820_6800 | ((rm & 31) << 16) | ((rn & 31) << 5) | (rt & 31)
}

#[inline(always)]
pub const fn enc_ldr_w_reg(rt: u32, rn: u32, rm: u32) -> u32 {
    0xb860_6800 | ((rm & 31) << 16) | ((rn & 31) << 5) | (rt & 31)
}

#[inline(always)]
pub const fn enc_str_w_reg(rt: u32, rn: u32, rm: u32) -> u32 {
    0xb820_6800 | ((rm & 31) << 16) | ((rn & 31) << 5) | (rt & 31)
}

#[inline(always)]
pub const fn enc_ldr_x_reg(rt: u32, rn: u32, rm: u32) -> u32 {
    0xf860_6800 | ((rm & 31) << 16) | ((rn & 31) << 5) | (rt & 31)
}

#[inline(always)]
pub const fn enc_str_x_reg(rt: u32, rn: u32, rm: u32) -> u32 {
    0xf820_6800 | ((rm & 31) << 16) | ((rn & 31) << 5) | (rt & 31)
}

#[inline(always)]
pub const fn enc_ldrb_uoff(rt: u32, rn: u32, off: u32) -> u32 {
    0x3940_0000 | ((off & 0xfff) << 10) | ((rn & 31) << 5) | (rt & 31)
}

#[inline(always)]
pub const fn enc_strb_uoff(rt: u32, rn: u32, off: u32) -> u32 {
    0x3900_0000 | ((off & 0xfff) << 10) | ((rn & 31) << 5) | (rt & 31)
}

#[inline(always)]
pub const fn enc_ldr_w_uoff(rt: u32, rn: u32, off_bytes: u32) -> u32 {
    0xb940_0000 | (((off_bytes / 4) & 0xfff) << 10) | ((rn & 31) << 5) | (rt & 31)
}

#[inline(always)]
pub const fn enc_str_w_uoff(rt: u32, rn: u32, off_bytes: u32) -> u32 {
    0xb900_0000 | (((off_bytes / 4) & 0xfff) << 10) | ((rn & 31) << 5) | (rt & 31)
}

#[inline(always)]
pub const fn enc_rev32(rd: u32, rn: u32) -> u32 {
    0x5ac0_0800 | ((rn & 31) << 5) | (rd & 31)
}

#[inline(always)]
pub const fn enc_rev64(rd: u32, rn: u32) -> u32 {
    0xdac0_0c00 | ((rn & 31) << 5) | (rd & 31)
}

#[inline(always)]
pub const fn enc_sub_sp_reg(rm: u32) -> u32 {
    // SUB SP, SP, Xm, UXTX
    0xcb20_63ff | ((rm & 31) << 16)
}

#[inline(always)]
pub const fn enc_add_sp_reg(rm: u32) -> u32 {
    // ADD SP, SP, Xm, UXTX
    0x8b20_63ff | ((rm & 31) << 16)
}

#[inline(always)]
pub const fn enc_adr(rd: u32, byte_delta: i32) -> u32 {
    let imm = (byte_delta as u32) & 0x1f_ffff;
    let immlo = imm & 3;
    let immhi = (imm >> 2) & 0x7_ffff;
    0x1000_0000 | (immlo << 29) | (immhi << 5) | (rd & 31)
}

#[inline(always)]
pub const fn enc_b(imm26_words: i32) -> u32 {
    0x1400_0000 | ((imm26_words as u32) & 0x03ff_ffff)
}

#[inline(always)]
pub const fn enc_bl(imm26_words: i32) -> u32 {
    0x9400_0000 | ((imm26_words as u32) & 0x03ff_ffff)
}

#[inline(always)]
pub const fn enc_blr(rn: u32) -> u32 {
    0xd63f_0000 | ((rn & 31) << 5)
}

#[inline(always)]
pub const fn enc_br(rn: u32) -> u32 {
    0xd61f_0000 | ((rn & 31) << 5)
}

/// ADRP Xd, #page_delta (signed 21-bit 4 KiB page offset from PC&~0xfff)
#[inline(always)]
pub const fn enc_adrp(rd: u32, page_delta: i32) -> u32 {
    let imm = (page_delta as u32) & 0x1f_ffff;
    let immlo = imm & 3;
    let immhi = (imm >> 2) & 0x7_ffff;
    0x9000_0000 | (immlo << 29) | (immhi << 5) | (rd & 31)
}

#[inline(always)]
pub const fn enc_cbz(rt: u32, imm19_words: i32) -> u32 {
    0xb400_0000 | (((imm19_words as u32) & 0x7_ffff) << 5) | (rt & 31)
}

/// STP Xt1, Xt2, [SP, #imm7*8]! (pre-index)
#[inline(always)]
pub const fn enc_stp_pre(rt1: u32, rt2: u32, rn: u32, imm_bytes: i32) -> u32 {
    let imm7 = ((imm_bytes / 8) as u32) & 0x7f;
    0xa980_0000 | (imm7 << 15) | ((rt2 & 31) << 10) | ((rn & 31) << 5) | (rt1 & 31)
}

/// LDP Xt1, Xt2, [SP], #imm7*8 (post-index)
#[inline(always)]
pub const fn enc_ldp_post(rt1: u32, rt2: u32, rn: u32, imm_bytes: i32) -> u32 {
    let imm7 = ((imm_bytes / 8) as u32) & 0x7f;
    0xa8c0_0000 | (imm7 << 15) | ((rt2 & 31) << 10) | ((rn & 31) << 5) | (rt1 & 31)
}

/// LDR Xt, [Xn, #uimm12*8]
#[inline(always)]
pub const fn enc_ldr_uoff(rt: u32, rn: u32, off_bytes: u32) -> u32 {
    let imm12 = (off_bytes / 8) & 0xfff;
    0xf940_0000 | (imm12 << 10) | ((rn & 31) << 5) | (rt & 31)
}

/// STR Xt, [Xn, #uimm12*8]
#[inline(always)]
pub const fn enc_str_uoff(rt: u32, rn: u32, off_bytes: u32) -> u32 {
    let imm12 = (off_bytes / 8) & 0xfff;
    0xf900_0000 | (imm12 << 10) | ((rn & 31) << 5) | (rt & 31)
}

/// SVC #0x80 (macOS arm64 syscall trap — used for minimal exit trampoline)
#[inline(always)]
pub const fn enc_svc(imm16: u16) -> u32 {
    0xd400_0001 | ((imm16 as u32) << 5)
}

#[inline]
pub fn emit_imm64(out: &mut Vec<u32>, rd: u32, val: i64) {
    let u = val as u64;
    if u <= 0xffff {
        out.push(enc_movz(rd, u as u16, 0));
        return;
    }
    if val < 0 && val >= -65536 {
        out.push(enc_movn(rd, (!u) as u16, 0));
        return;
    }
    out.push(enc_movz(rd, (u & 0xffff) as u16, 0));
    let p1 = ((u >> 16) & 0xffff) as u16;
    let p2 = ((u >> 32) & 0xffff) as u16;
    let p3 = ((u >> 48) & 0xffff) as u16;
    if p1 != 0 { out.push(enc_movk(rd, p1, 16)); }
    if p2 != 0 { out.push(enc_movk(rd, p2, 32)); }
    if p3 != 0 { out.push(enc_movk(rd, p3, 48)); }
}

// ── Relocation & CodeSlab structures ────────────────────────────────────────

pub const RELOC_BL26_DEF: u8 = 1;       // target_id = def_id -> `bl` to user function
pub const RELOC_B26_DEF: u8 = 8;        // target_id = def_id -> tail branch to user function
pub const RELOC_RUNTIME_ALLOC: u8 = 2;  // legacy alias
pub const RELOC_BL26_RT: u8 = 3;        // target_id = RT_* runtime helper id -> `bl`
pub const RELOC_RODATA_ADRP_ADD: u8 = 4;// target_id = byte offset in IrSlab.rodata -> `adrp + add`
pub const RELOC_FN_ADRP_ADD: u8 = 5;    // target_id = def_id -> `adrp + add` (or `adr`) to fn addr
pub const RELOC_BL26_EXTERN: u8 = 6;    // target_id = extern stub index -> `bl` to __stubs[i]
pub const RELOC_DATA_ADRP_ADD: u8 = 7;  // target_id = byte offset in __DATA -> `adrp + add`

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct CodeReloc {
    pub word_idx: u32,
    pub target_id: u32,
    pub kind: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct EmittedFn {
    pub def_id: u32,
    pub mod_id: u32,
    pub name_hash: u64,
    pub word_offset: u32,
    pub word_len: u32,
    pub arity: u16,
    pub is_leaf: u8,
}

pub struct CodeSlab {
    pub words: Vec<u32>,
    pub fns: Vec<EmittedFn>,
    pub relocs: Vec<CodeReloc>,
    pub resolved_bl_count: usize,
    pub codegen_ms: f64,
    pub merge_reloc_ms: f64,
}

struct LocalCodeChunk {
    words: Vec<u32>,
    fns: Vec<EmittedFn>,
    relocs: Vec<CodeReloc>,
}

/// Fast direct AArch64 emission for a single function from `IrSlab`.
/// Uses register slots `x9..x15` for vregs `0..6` (or stack spills `[sp, #off]` for `>= 7`)
/// so every arithmetic/control-flow instruction maps 1:1 to real ARM64 opcodes!
fn emit_fn_aarch64(
    ir: &IrSlab,
    fm: IrFnMeta,
    out: &mut Vec<u32>,
    relocs: &mut Vec<CodeReloc>,
    label_pos: &mut Vec<u32>,
    fixups: &mut Vec<(u32, u32, bool)>, // (word_idx, label_id, is_cbz_with_reg_in_word)
    ra_scratch: &mut RegAllocScratch,
) {
    // 16-byte align function entry (4 words)
    while (out.len() & 3) != 0 {
        out.push(enc_nop());
    }

    let inst_start = fm.inst_start as usize;
    let inst_end = inst_start + fm.inst_len as usize;
    let has_rt_call = ir.op[inst_start..inst_end].iter().enumerate().any(|(k, &op)| {
        matches!(
            op,
            IR_ALLOC_CLOSURE
                | IR_RC_DUP
                | IR_RC_DROP
                | IR_CALL_EXTERN
                | IR_CALL_DIRECT
                | IR_CALL_DIRECT_N
                | IR_CALL_INDIRECT
                | IR_CALL_INDIRECT_N
        ) || (op == IR_ALLOC_OBJ && ir.src_b[inst_start + k] > 0)
            || (op == IR_CALL_RT
                && !matches!(
                    ir.src_a[inst_start + k] as u16,
                    RT_BUF_LEN
                        | RT_BUF_DATA
                        | RT_BUF_GET_U8
                        | RT_BUF_GET_U32
                        | RT_BUF_GET_U64
                        | RT_BUF_SET_U8
                        | RT_BUF_SET_U32
                        | RT_BUF_SET_U64
                        | RT_BUF_SET_U32_BE
                ))
    });
    let is_leaf = fm.is_leaf != 0 && !has_rt_call;

    // LLVM `RAGreedy`-style priority-queue register allocation + stack-slot coloring:
    // - Non-call-crossing ranges prefer caller-saved `x9, x10, x13, x14, x15` (0 prologue cost).
    // - Call-crossing ranges allocate from callee-saved `x19..x28` (saved only for used pairs).
    // - Small constants rematerialize inline (`movz`/`movn`, 0 stack traffic).
    // - Spilled intervals are graph-colored onto shared stack slots (no frame cap!).
    allocate_greedy_aarch64_in_place(ir, fm, ra_scratch);
    let locs = &ra_scratch.locs;
    let save_pairs = ra_scratch.used_callee_pair_count;
    let spill_slots = ra_scratch.num_spill_slots as usize;
    // AAPCS64 passes integer words after x7 at the caller's SP. Reserve
    // the largest outgoing area once, below the frame record and spills.
    let outgoing = if is_leaf { 0 } else {
        let words = (inst_start..inst_end)
            .filter(|&i| matches!(ir.op[i], IR_CALL_DIRECT_N | IR_CALL_INDIRECT_N | IR_CALL_RT))
            .map(|i| ir.src_b[i].saturating_sub(8) as u64)
            .max().unwrap_or(0);
        (words * 8 + 15) & !15
    };
    let need_frame = !is_leaf || save_pairs > 0 || spill_slots > 0;
    let spill_base_off: u64 = 16 + (save_pairs as u64) * 16;
    let frame_bytes: i64 = if need_frame {
        let raw = (spill_base_off as usize) + spill_slots * 8;
        ((raw + 15) & !15) as i64
    } else {
        0
    };

    if need_frame {
        if frame_bytes <= 504 {
            out.push(enc_stp_pre(X29, X30, SP, -(frame_bytes as i32)));
        } else if frame_bytes <= 4080 {
            out.push(enc_sub_imm(SP, SP, frame_bytes as u32));
            out.push(enc_str_uoff(X29, SP, 0));
            out.push(enc_str_uoff(X30, SP, 8));
        } else {
            emit_imm64(out, X16, frame_bytes);
            out.push(enc_sub_sp_reg(X16));
            out.push(enc_str_uoff(X29, SP, 0));
            out.push(enc_str_uoff(X30, SP, 8));
        }
        out.push(enc_mov_sp(X29, SP));
        for p in 0..save_pairs {
            let r1 = 19 + (p as u32) * 2;
            let r2 = r1 + 1;
            let off = 16 + (p as u32) * 16;
            out.push(enc_str_uoff(r1, SP, off));
            out.push(enc_str_uoff(r2, SP, off + 8));
        }
    }

    if outgoing > 4080 {
        emit_imm64(out, X16, outgoing as i64);
        out.push(enc_sub_sp_reg(X16));
    } else if outgoing != 0 {
        out.push(enc_sub_imm(SP, SP, outgoing as u32));
    }
    let spill_base_off = spill_base_off + outgoing;

    // Arbitrary-offset stack load/store (zero 32 KiB cutoff!).
    #[inline(always)]
    fn emit_ldr_sp(rt: u32, off: u64, out: &mut Vec<u32>) {
        if off <= 32760 {
            out.push(enc_ldr_uoff(rt, SP, off as u32));
        } else {
            emit_imm64(out, X17, off as i64);
            // ADD X17, SP, X17, UXTX
            out.push(0x8b20_63e0 | (X17 << 16) | (SP << 5) | X17);
            out.push(enc_ldr_uoff(rt, X17, 0));
        }
    }

    #[inline(always)]
    fn emit_str_sp(rt: u32, off: u64, out: &mut Vec<u32>) {
        if off <= 32760 {
            out.push(enc_str_uoff(rt, SP, off as u32));
        } else {
            emit_imm64(out, X17, off as i64);
            out.push(0x8b20_63e0 | (X17 << 16) | (SP << 5) | X17);
            out.push(enc_str_uoff(rt, X17, 0));
        }
    }

    #[inline(always)]
    fn emit_ldr_field(rt: u32, base: u32, byte_off: u64, out: &mut Vec<u32>) {
        if byte_off <= 32760 {
            out.push(enc_ldr_uoff(rt, base, byte_off as u32));
        } else {
            emit_imm64(out, X17, byte_off as i64);
            out.push(enc_ldr_x_reg(rt, base, X17));
        }
    }

    #[inline(always)]
    fn emit_str_field(rt: u32, base: u32, byte_off: u64, out: &mut Vec<u32>) {
        if byte_off <= 32760 {
            out.push(enc_str_uoff(rt, base, byte_off as u32));
        } else {
            emit_imm64(out, X17, byte_off as i64);
            out.push(enc_str_x_reg(rt, base, X17));
        }
    }

    // Helper: load vreg `v` into physical register `scratch` (returns actual reg holding `v`)
    #[inline(always)]
    fn load_vreg(v: u32, scratch: u32, locs: &[VRegLoc], spill_base: u64, out: &mut Vec<u32>) -> u32 {
        match locs.get(v as usize).copied().unwrap_or(VRegLoc::Dead) {
            VRegLoc::Reg(r) => r as u32,
            VRegLoc::Remat(val) => {
                emit_imm64(out, scratch, val);
                scratch
            }
            VRegLoc::Spill(slot) => {
                emit_ldr_sp(scratch, spill_base + (slot as u64) * 8, out);
                scratch
            }
            VRegLoc::Dead => {
                out.push(enc_movz(scratch, 0, 0));
                scratch
            }
        }
    }

    #[inline(always)]
    fn dst_reg(v: u32, locs: &[VRegLoc]) -> u32 {
        match locs.get(v as usize).copied().unwrap_or(VRegLoc::Dead) {
            VRegLoc::Reg(r) => r as u32,
            _ => X16,
        }
    }

    #[inline(always)]
    fn store_dst(v: u32, reg: u32, locs: &[VRegLoc], spill_base: u64, out: &mut Vec<u32>) {
        if let Some(VRegLoc::Spill(slot)) = locs.get(v as usize).copied() {
            emit_str_sp(reg, spill_base + (slot as u64) * 8, out);
        }
    }

    let restore_frame = |out: &mut Vec<u32>| {
        if outgoing > 4080 {
            emit_imm64(out, X16, outgoing as i64);
            out.push(enc_add_sp_reg(X16));
        } else if outgoing != 0 {
            out.push(enc_add_imm(SP, SP, outgoing as u32));
        }
        if need_frame {
            for p in 0..save_pairs {
                let r1 = 19 + (p as u32) * 2;
                let r2 = r1 + 1;
                let off = 16 + (p as u32) * 16;
                out.push(enc_ldr_uoff(r1, SP, off));
                out.push(enc_ldr_uoff(r2, SP, off + 8));
            }
            if frame_bytes <= 504 {
                out.push(enc_ldp_post(X29, X30, SP, frame_bytes as i32));
            } else if frame_bytes <= 4080 {
                out.push(enc_ldr_uoff(X29, SP, 0));
                out.push(enc_ldr_uoff(X30, SP, 8));
                out.push(enc_add_imm(SP, SP, frame_bytes as u32));
            } else {
                out.push(enc_ldr_uoff(X29, SP, 0));
                out.push(enc_ldr_uoff(X30, SP, 8));
                emit_imm64(out, X16, frame_bytes);
                out.push(enc_add_sp_reg(X16));
            }
        }
    };

    label_pos.clear();
    fixups.clear();

    let mut instructions = inst_start..inst_end;
    while let Some(i) = instructions.next() {
        let op = unsafe { *ir.op.get_unchecked(i) };
        if op == IR_NOP {
            continue;
        }
        let dst = unsafe { *ir.dst.get_unchecked(i) };
        let sa = unsafe { *ir.src_a.get_unchecked(i) };
        let sb = unsafe { *ir.src_b.get_unchecked(i) };

        match op {
            IR_CONST_I64 | IR_CONST_F64 => {
                match locs.get(dst as usize).copied().unwrap_or(VRegLoc::Dead) {
                    VRegLoc::Dead | VRegLoc::Remat(_) => {}
                    _ => {
                        let imm = (sa as u64 | ((sb as u64) << 32)) as i64;
                        let rd = dst_reg(dst, locs);
                        emit_imm64(out, rd, imm);
                        store_dst(dst, rd, locs, spill_base_off, out);
                    }
                }
            }
            IR_CONST_STR => {
                if !matches!(locs.get(dst as usize).copied(), None | Some(VRegLoc::Dead)) {
                    let rd = dst_reg(dst, locs);
                    let widx = out.len() as u32;
                    out.push(enc_adrp(rd, 0));
                    out.push(enc_add_imm(rd, rd, 0));
                    relocs.push(CodeReloc {
                        word_idx: widx,
                        target_id: sa,
                        kind: RELOC_RODATA_ADRP_ADD,
                    });
                    store_dst(dst, rd, locs, spill_base_off, out);
                }
            }
            IR_PARAM => {
                if !matches!(locs.get(dst as usize).copied(), None | Some(VRegLoc::Dead)) {
                    let rd = dst_reg(dst, locs);
                    if sa >= 8 {
                        emit_ldr_sp(rd, outgoing + frame_bytes as u64 + (sa - 8) as u64 * 8, out);
                    } else if rd != sa {
                        out.push(enc_mov_reg(rd, sa));
                    }
                    store_dst(dst, rd, locs, spill_base_off, out);
                }
            }
            IR_ARG => {
                let rs = load_vreg(sa, if dst < 8 { dst } else { X16 }, locs, spill_base_off, out);
                if dst >= 8 {
                    emit_str_sp(rs, (dst - 8) as u64 * 8, out);
                } else if rs != dst {
                    out.push(enc_mov_reg(dst, rs));
                }
            }
            IR_MOV => {
                if !matches!(locs.get(dst as usize).copied(), None | Some(VRegLoc::Dead)) {
                    let rd = dst_reg(dst, locs);
                    let rs = load_vreg(sa, rd, locs, spill_base_off, out);
                    if rd != rs {
                        out.push(enc_mov_reg(rd, rs));
                    }
                    store_dst(dst, rd, locs, spill_base_off, out);
                }
            }
            IR_ADD | IR_SUB | IR_MUL | IR_UMULH | IR_DIV | IR_MOD | IR_UDIV | IR_UMOD | IR_AND | IR_OR
            | IR_BIT_AND | IR_BIT_OR | IR_BIT_XOR | IR_SHL | IR_SHR | IR_ASHR => {
                let ra = load_vreg(sa, X16, locs, spill_base_off, out);
                let rb = load_vreg(sb, X12, locs, spill_base_off, out);
                let rd = dst_reg(dst, locs);
                match op {
                    IR_ADD => out.push(enc_add_reg(rd, ra, rb)),
                    IR_SUB => out.push(enc_sub_reg(rd, ra, rb)),
                    IR_MUL => out.push(enc_mul(rd, ra, rb)),
                    IR_UMULH => out.push(0x9bc0_7c00 | (rb << 16) | (ra << 5) | rd),
                    IR_DIV => out.push(enc_sdiv(rd, ra, rb)),
                    IR_MOD => {
                        out.push(enc_sdiv(X11, ra, rb));
                        out.push(enc_msub(rd, X11, rb, ra));
                    }
                    IR_UDIV => out.push(enc_udiv(rd, ra, rb)),
                    IR_UMOD => {
                        out.push(enc_udiv(X11, ra, rb));
                        out.push(enc_msub(rd, X11, rb, ra));
                    }
                    IR_AND | IR_BIT_AND => out.push(enc_and_reg(rd, ra, rb)),
                    IR_OR | IR_BIT_OR => out.push(enc_orr_reg(rd, ra, rb)),
                    IR_BIT_XOR => out.push(enc_eor_reg(rd, ra, rb)),
                    IR_SHL => out.push(enc_lslv(rd, ra, rb)),
                    IR_SHR => out.push(enc_lsrv(rd, ra, rb)),
                    IR_ASHR => out.push(enc_asrv(rd, ra, rb)),
                    _ => {}
                }
                store_dst(dst, rd, locs, spill_base_off, out);
            }
            IR_NEG => {
                let ra = load_vreg(sa, X16, locs, spill_base_off, out);
                let rd = dst_reg(dst, locs);
                out.push(enc_sub_reg(rd, XZR, ra));
                store_dst(dst, rd, locs, spill_base_off, out);
            }
            IR_NOT => {
                let ra = load_vreg(sa, X16, locs, spill_base_off, out);
                let rd = dst_reg(dst, locs);
                out.push(enc_cmp_imm(ra, 0));
                out.push(enc_cset(rd, COND_EQ));
                store_dst(dst, rd, locs, spill_base_off, out);
            }
            IR_BNOT => {
                let ra = load_vreg(sa, X16, locs, spill_base_off, out);
                let rd = dst_reg(dst, locs);
                out.push(enc_mvn(rd, ra));
                store_dst(dst, rd, locs, spill_base_off, out);
            }
            IR_CMP_EQ | IR_CMP_NE | IR_CMP_LT | IR_CMP_LE | IR_CMP_GT | IR_CMP_GE
            | IR_CMP_ULT | IR_CMP_ULE | IR_CMP_UGT | IR_CMP_UGE => {
                let ra = load_vreg(sa, X16, locs, spill_base_off, out);
                let rb = load_vreg(sb, X12, locs, spill_base_off, out);
                let rd = dst_reg(dst, locs);
                out.push(enc_cmp_reg(ra, rb));
                let cond = match op {
                    IR_CMP_EQ => COND_EQ,
                    IR_CMP_NE => COND_NE,
                    IR_CMP_LT => COND_LT,
                    IR_CMP_LE => COND_LE,
                    IR_CMP_GT => COND_GT,
                    IR_CMP_GE => COND_GE,
                    IR_CMP_ULT => COND_LO,
                    IR_CMP_ULE => COND_LS,
                    IR_CMP_UGT => COND_HI,
                    _ => COND_HS,
                };
                out.push(enc_cset(rd, cond));
                store_dst(dst, rd, locs, spill_base_off, out);
            }
            IR_CALL_DIRECT | IR_CALL_DIRECT_N => {
                if op == IR_CALL_DIRECT && sb != NO_VREG {
                    let ra = load_vreg(sb, X0, locs, spill_base_off, out);
                    if ra != X0 {
                        out.push(enc_mov_reg(X0, ra));
                    }
                }
                // Restoring SP discards outgoing stack arguments. Only
                // register arguments survive the jump to a sibling entry.
                let tail = sa != u32::MAX && (op == IR_CALL_DIRECT || sb <= 8)
                    && i + 1 < inst_end && ir.op[i + 1] == IR_RET
                    && dst != NO_VREG && ir.src_a[i + 1] == dst;
                if tail {
                    restore_frame(out);
                    instructions.next(); // consume the return
                }
                let widx = out.len() as u32;
                out.push(if tail { enc_b(0) } else { enc_bl(0) });
                if sa != u32::MAX {
                    relocs.push(CodeReloc {
                        word_idx: widx,
                        target_id: sa,
                        kind: if tail { RELOC_B26_DEF } else { RELOC_BL26_DEF },
                    });
                }
                if tail { continue; }
                if !matches!(locs.get(dst as usize).copied(), None | Some(VRegLoc::Dead)) {
                    let rd = dst_reg(dst, locs);
                    if rd != X0 {
                        out.push(enc_mov_reg(rd, X0));
                    }
                    store_dst(dst, rd, locs, spill_base_off, out);
                }
            }
            IR_CALL_INDIRECT => {
                if sb != NO_VREG {
                    let ra = load_vreg(sb, X0, locs, spill_base_off, out);
                    if ra != X0 {
                        out.push(enc_mov_reg(X0, ra));
                    }
                }
                let rf = load_vreg(sa, X16, locs, spill_base_off, out);
                out.push(enc_blr(rf));
                if !matches!(locs.get(dst as usize).copied(), None | Some(VRegLoc::Dead)) {
                    let rd = dst_reg(dst, locs);
                    if rd != X0 {
                        out.push(enc_mov_reg(rd, X0));
                    }
                    store_dst(dst, rd, locs, spill_base_off, out);
                }
            }
            IR_CALL_INDIRECT_N => {
                let rf = load_vreg(sa, X16, locs, spill_base_off, out);
                out.push(enc_blr(rf));
                if !matches!(locs.get(dst as usize).copied(), None | Some(VRegLoc::Dead)) {
                    let rd = dst_reg(dst, locs);
                    if rd != X0 {
                        out.push(enc_mov_reg(rd, X0));
                    }
                    store_dst(dst, rd, locs, spill_base_off, out);
                }
            }
            IR_CALL_RT => {
                let rt_id = sa as u16;
                let dst_dead = matches!(locs.get(dst as usize).copied(), None | Some(VRegLoc::Dead));
                let rd = dst_reg(dst, locs);
                match rt_id {
                    crate::runtime_abi::RT_TRAP => out.push(0xd420_0000), // brk #0
                    RT_BUF_LEN => {
                        if !dst_dead {
                            out.push(enc_ldr_uoff(rd, X0, 8));
                        }
                    }
                    RT_BUF_DATA => {
                        if !dst_dead {
                            out.push(enc_ldr_uoff(rd, X0, 0));
                        }
                    }
                    RT_BUF_GET_U8 => {
                        if !dst_dead {
                            out.push(enc_ldr_uoff(X16, X0, 0));
                            out.push(enc_ldrb_reg(rd, X16, 1));
                        }
                    }
                    RT_BUF_GET_U32 => {
                        if !dst_dead {
                            out.push(enc_ldr_uoff(X16, X0, 0));
                            out.push(enc_ldr_w_reg(rd, X16, 1));
                        }
                    }
                    RT_BUF_GET_U64 => {
                        if !dst_dead {
                            out.push(enc_ldr_uoff(X16, X0, 0));
                            out.push(enc_ldr_x_reg(rd, X16, 1));
                        }
                    }
                    RT_BUF_SET_U8 => {
                        out.push(enc_ldr_uoff(X16, X0, 0));
                        out.push(enc_strb_reg(2, X16, 1));
                        if !dst_dead && rd != X0 { out.push(enc_mov_reg(rd, X0)); }
                    }
                    RT_BUF_SET_U32 => {
                        out.push(enc_ldr_uoff(X16, X0, 0));
                        out.push(enc_str_w_reg(2, X16, 1));
                        if !dst_dead && rd != X0 { out.push(enc_mov_reg(rd, X0)); }
                    }
                    RT_BUF_SET_U64 => {
                        out.push(enc_ldr_uoff(X16, X0, 0));
                        out.push(enc_str_x_reg(2, X16, 1));
                        if !dst_dead && rd != X0 { out.push(enc_mov_reg(rd, X0)); }
                    }
                    RT_BUF_SET_U32_BE => {
                        out.push(enc_rev32(X11, 2));
                        out.push(enc_ldr_uoff(X16, X0, 0));
                        out.push(enc_str_w_reg(X11, X16, 1));
                        if !dst_dead && rd != X0 { out.push(enc_mov_reg(rd, X0)); }
                    }
                    _ => {
                        let widx = out.len() as u32;
                        out.push(enc_bl(0));
                        relocs.push(CodeReloc {
                            word_idx: widx,
                            target_id: sa,
                            kind: RELOC_BL26_RT,
                        });
                        if !dst_dead && crate::runtime_abi::system_call(sa as usize).is_some_and(|c| c.int_result) {
                            out.push(0x9340_7c00 | rd); // sxtw rd, w0
                        } else if !dst_dead && rd != X0 {
                            out.push(enc_mov_reg(rd, X0));
                        }
                    }
                }
                store_dst(dst, rd, locs, spill_base_off, out);
            }
            IR_ALLOC_OBJ => {
                let rd = dst_reg(dst, locs);
                if sb == 0 {
                    if !matches!(locs.get(dst as usize).copied(), None | Some(VRegLoc::Dead)) {
                        emit_imm64(out, rd, sa as i64);
                    }
                } else {
                    emit_imm64(out, X0, (sb as i64) * 8);
                    emit_imm64(out, 1, sa as i64);
                    emit_imm64(out, 2, 0);
                    let widx = out.len() as u32;
                    out.push(enc_bl(0));
                    relocs.push(CodeReloc {
                        word_idx: widx,
                        target_id: RT_ALLOC_CTOR as u32,
                        kind: RELOC_BL26_RT,
                    });
                    if !matches!(locs.get(dst as usize).copied(), None | Some(VRegLoc::Dead)) && rd != X0 {
                        out.push(enc_mov_reg(rd, X0));
                    }
                }
                store_dst(dst, rd, locs, spill_base_off, out);
            }
            IR_ALLOC_CLOSURE => {
                let rf = load_vreg(sa, X0, locs, spill_base_off, out);
                if rf != X0 {
                    out.push(enc_mov_reg(X0, rf));
                }
                emit_imm64(out, 1, 1);
                emit_imm64(out, 2, sb as i64);
                emit_imm64(out, 3, 0);
                let widx = out.len() as u32;
                out.push(enc_bl(0));
                relocs.push(CodeReloc {
                    word_idx: widx,
                    target_id: RT_ALLOC_CLOSURE as u32,
                    kind: RELOC_BL26_RT,
                });
                if !matches!(locs.get(dst as usize).copied(), None | Some(VRegLoc::Dead)) {
                    let rd = dst_reg(dst, locs);
                    if rd != X0 {
                        out.push(enc_mov_reg(rd, X0));
                    }
                    store_dst(dst, rd, locs, spill_base_off, out);
                }
            }
            IR_LOAD_TAG => {
                let ro = load_vreg(sa, X12, locs, spill_base_off, out);
                let rd = dst_reg(dst, locs);
                if rd != ro {
                    out.push(enc_mov_reg(rd, ro));
                }
                out.push(enc_cmp_imm_lsl12(ro, 1));
                out.push(enc_b_cond(COND_LO, 3));
                out.push(enc_ldur(rd, ro, -8));
                out.push(enc_and_mask24(rd, rd));
                store_dst(dst, rd, locs, spill_base_off, out);
            }
            IR_RC_DUP => {
                let ro = load_vreg(sa, X0, locs, spill_base_off, out);
                if ro != X0 {
                    out.push(enc_mov_reg(X0, ro));
                }
                let widx = out.len() as u32;
                out.push(enc_bl(0));
                relocs.push(CodeReloc {
                    word_idx: widx,
                    target_id: RT_RC_DUP as u32,
                    kind: RELOC_BL26_RT,
                });
            }
            IR_RC_DROP => {
                let ro = load_vreg(sa, X0, locs, spill_base_off, out);
                if ro != X0 {
                    out.push(enc_mov_reg(X0, ro));
                }
                let widx = out.len() as u32;
                out.push(enc_bl(0));
                relocs.push(CodeReloc {
                    word_idx: widx,
                    target_id: RT_RC_DROP as u32,
                    kind: RELOC_BL26_RT,
                });
            }
            IR_LOAD_FIELD | IR_LOAD_RAW => {
                if !matches!(locs.get(dst as usize).copied(), None | Some(VRegLoc::Dead)) {
                    let ro = load_vreg(sa, X16, locs, spill_base_off, out);
                    let rd = dst_reg(dst, locs);
                    if op == IR_LOAD_RAW {
                        out.push(match sb {
                            8 => enc_ldrb_uoff(rd, ro, 0),
                            16 => 0x7940_0000 | (ro << 5) | rd, // ldrh
                            32 => enc_ldr_w_uoff(rd, ro, 0),
                            64 => enc_ldr_uoff(rd, ro, 0),
                            _ => unreachable!("invalid load width"),
                        });
                    } else {
                        emit_ldr_field(rd, ro, (sb as u64) * 8, out);
                    }
                    store_dst(dst, rd, locs, spill_base_off, out);
                }
            }
            IR_STORE_FIELD => {
                let ro = load_vreg(dst, X16, locs, spill_base_off, out);
                let rv = load_vreg(sa, X12, locs, spill_base_off, out);
                emit_str_field(rv, ro, (sb as u64) * 8, out);
            }
            IR_GLOBAL_ADDR => {
                if !matches!(locs.get(dst as usize).copied(), None | Some(VRegLoc::Dead)) {
                    let rd = dst_reg(dst, locs);
                    let widx = out.len() as u32;
                    out.push(enc_nop());
                    out.push(enc_adr(rd, 0));
                    relocs.push(CodeReloc {
                        word_idx: widx,
                        target_id: sa,
                        kind: RELOC_FN_ADRP_ADD,
                    });
                    store_dst(dst, rd, locs, spill_base_off, out);
                }
            }
            IR_LABEL => {
                let lid = dst as usize;
                if lid >= label_pos.len() {
                    label_pos.resize(lid + 1, u32::MAX);
                }
                label_pos[lid] = out.len() as u32;
            }
            IR_BR => {
                let widx = out.len() as u32;
                out.push(enc_b(0));
                fixups.push((widx, dst, false));
            }
            IR_BR_IF_ZERO => {
                let rc = load_vreg(sa, X16, locs, spill_base_off, out);
                let widx = out.len() as u32;
                out.push(enc_cbz(rc, 0));
                fixups.push((widx, dst, true));
            }
            IR_RET => {
                if sa != NO_VREG {
                    let rv = load_vreg(sa, X0, locs, spill_base_off, out);
                    if rv != X0 {
                        out.push(enc_mov_reg(X0, rv));
                    }
                } else {
                    out.push(enc_movz(X0, 0, 0));
                }
                restore_frame(out);
                out.push(enc_ret());
            }
            _ => {}
        }
    }

    // Patch all intra-function `b` / `cbz` local label offsets!
    for &(widx, lid, is_cbz) in fixups.iter() {
        if (lid as usize) < label_pos.len() {
            let target = label_pos[lid as usize];
            if target != u32::MAX {
                let delta = (target as i64 - widx as i64) as i32;
                if is_cbz {
                    let reg = out[widx as usize] & 31;
                    out[widx as usize] = enc_cbz(reg, delta);
                } else {
                    out[widx as usize] = enc_b(delta);
                }
            }
        }
    }
}

/// Phase 5A end-to-end: compile ALL ~29,258 functions in `IrSlab` directly to native
/// Apple Silicon ARM64 machine code across 18 cores + resolve all `bl` call relocations!
pub fn compile_aarch64_parallel(ir: &IrSlab, total_defs: usize) -> CodeSlab {
    let t_cg = Instant::now();
    let total_fns = ir.fns.len();
    let num_groups = 72usize.min(total_fns.max(1));
    let fns_per_group = (total_fns + num_groups - 1) / num_groups;

    let chunks: Vec<LocalCodeChunk> = (0..num_groups)
        .into_par_iter()
        .map(|g| {
            let f0 = g * fns_per_group;
            let f1 = ((g + 1) * fns_per_group).min(total_fns);
            if f0 >= f1 {
                return LocalCodeChunk {
                    words: Vec::new(),
                    fns: Vec::new(),
                    relocs: Vec::new(),
                };
            }
            let est_insts: usize = ir.fns[f0..f1].iter().map(|f| f.inst_len as usize).sum();
            let mut words = Vec::with_capacity(est_insts * 2 + (f1 - f0) * 6);
            let mut fns = Vec::with_capacity(f1 - f0);
            let mut relocs = Vec::with_capacity(est_insts / 6);
            let mut label_pos = Vec::with_capacity(32);
            let mut fixups = Vec::with_capacity(32);
            let mut ra_scratch = RegAllocScratch::new();

            for i in f0..f1 {
                let fm = ir.fns[i];
                // Align entry before recording start offset
                while (words.len() & 3) != 0 {
                    words.push(enc_nop());
                }
                let start_w = words.len() as u32;
                emit_fn_aarch64(
                    ir,
                    fm,
                    &mut words,
                    &mut relocs,
                    &mut label_pos,
                    &mut fixups,
                    &mut ra_scratch,
                );
                let len_w = (words.len() as u32) - start_w;
                fns.push(EmittedFn {
                    def_id: fm.def_id,
                    mod_id: fm.mod_id,
                    name_hash: fm.name_hash,
                    word_offset: start_w,
                    word_len: len_w,
                    arity: fm.arity,
                    is_leaf: fm.is_leaf,
                });
            }
            // Pad chunk end to 16 bytes so every chunk base stays 16-byte aligned!
            while (words.len() & 3) != 0 {
                words.push(enc_nop());
            }
            LocalCodeChunk { words, fns, relocs }
        })
        .collect();
    let codegen_ms = t_cg.elapsed().as_secs_f64() * 1000.0;

    // Parallel merge + build `def_id -> word_offset` table + patch all `bl` relocations!
    let t_mr = Instant::now();
    let mut word_bases = Vec::with_capacity(chunks.len());
    let mut fn_bases = Vec::with_capacity(chunks.len());
    let mut rel_bases = Vec::with_capacity(chunks.len());
    let mut total_words = 0usize;
    let mut total_emitted_fns = 0usize;
    let mut total_relocs = 0usize;
    for ch in &chunks {
        word_bases.push(total_words as u32);
        fn_bases.push(total_emitted_fns);
        rel_bases.push(total_relocs);
        total_words += ch.words.len();
        total_emitted_fns += ch.fns.len();
        total_relocs += ch.relocs.len();
    }

    let mut words: Vec<u32> = Vec::with_capacity(total_words);
    let mut fns: Vec<EmittedFn> = Vec::with_capacity(total_emitted_fns);
    let mut relocs: Vec<CodeReloc> = Vec::with_capacity(total_relocs);
    unsafe {
        words.set_len(total_words);
        fns.set_len(total_emitted_fns);
        relocs.set_len(total_relocs);
    }

    let pw = words.as_mut_ptr() as usize;
    let pf = fns.as_mut_ptr() as usize;
    let pr = relocs.as_mut_ptr() as usize;

    chunks.par_iter().enumerate().for_each(|(i, ch)| {
        let wb = word_bases[i];
        let fb = fn_bases[i];
        let rb = rel_bases[i];
        if !ch.words.is_empty() {
            unsafe {
                std::ptr::copy_nonoverlapping(
                    ch.words.as_ptr(),
                    (pw as *mut u32).add(wb as usize),
                    ch.words.len(),
                );
            }
        }
        for (k, f) in ch.fns.iter().enumerate() {
            let mut ef = *f;
            ef.word_offset += wb;
            unsafe {
                *(pf as *mut EmittedFn).add(fb + k) = ef;
            }
        }
        for (k, r) in ch.relocs.iter().enumerate() {
            let mut nr = *r;
            nr.word_idx += wb;
            unsafe {
                *(pr as *mut CodeReloc).add(rb + k) = nr;
            }
        }
    });

    // Build dense `def_to_word[def_id] = word_offset` and resolve `RELOC_BL26_DEF` in parallel!
    let mut def_to_word = vec![u32::MAX; total_defs.max(1)];
    for f in &fns {
        if (f.def_id as usize) < def_to_word.len() {
            def_to_word[f.def_id as usize] = f.word_offset;
        }
    }

    let words_addr = words.as_mut_ptr() as usize;
    let resolved_bl_count: usize = relocs
        .par_iter()
        .map(|r| {
            if matches!(r.kind, RELOC_BL26_DEF | RELOC_B26_DEF) && (r.target_id as usize) < def_to_word.len() {
                let target_w = def_to_word[r.target_id as usize];
                if target_w != u32::MAX {
                    let delta = (target_w as i64 - r.word_idx as i64) as i32;
                    if delta >= -(1 << 25) && delta < (1 << 25) {
                        unsafe {
                            *((words_addr as *mut u32).add(r.word_idx as usize)) = if r.kind == RELOC_B26_DEF { enc_b(delta) } else { enc_bl(delta) };
                        }
                        return 1usize;
                    }
                }
            } else if r.kind == RELOC_FN_ADRP_ADD && (r.target_id as usize) < def_to_word.len() {
                let target_w = def_to_word[r.target_id as usize];
                if target_w != u32::MAX {
                    // Word `r.word_idx + 1` holds `enc_adr(rd, 0)`. Patch PC-relative `adr` if within ±1 MiB!
                    let adr_w = (r.word_idx + 1) as i64;
                    let delta_bytes = (target_w as i64 - adr_w) * 4;
                    if delta_bytes >= -(1 << 20) && delta_bytes < (1 << 20) {
                        unsafe {
                            let p = (words_addr as *mut u32).add(adr_w as usize);
                            let rd = *p & 31;
                            *p = enc_adr(rd, delta_bytes as i32);
                        }
                        return 1usize;
                    }
                }
            }
            0usize
        })
        .sum();
    let merge_reloc_ms = t_mr.elapsed().as_secs_f64() * 1000.0;

    CodeSlab {
        words,
        fns,
        relocs,
        resolved_bl_count,
        codegen_ms,
        merge_reloc_ms,
    }
}
