//! Phase 5C: 18-Core Direct x86_64 (SysV AMD64 Linux ABI) Dev Backend.
//!
//! Emits real x86_64 machine-code bytes directly from the exact same flat `IrSlab`
//! across 72 parallel batches into one contiguous `X86CodeSlab`, resolving all
//! intra-stdlib `call rel32` relocations in parallel — ZERO LLVM, ZERO GCC/Clang!

use crate::ir_slab::*;
use crate::regalloc::{allocate_greedy_x86_64_in_place, RegAllocScratch, VRegLoc};
use crate::runtime_abi::*;
use rayon::prelude::*;
use std::time::Instant;

// ── x86_64 register encodings (0..15) ───────────────────────────────────────
pub const RAX: u8 = 0;
pub const RCX: u8 = 1;
pub const RDX: u8 = 2;
pub const RBX: u8 = 3;
pub const RSP: u8 = 4;
pub const RBP: u8 = 5;
pub const RSI: u8 = 6;
pub const RDI: u8 = 7;
pub const R8: u8 = 8;
pub const R9: u8 = 9;
pub const R10: u8 = 10;
pub const R11: u8 = 11;
pub const R12: u8 = 12;
pub const R13: u8 = 13;
pub const R14: u8 = 14;
pub const R15: u8 = 15;

/// SysV AMD64 integer parameter registers (`rdi, rsi, rdx, rcx, r8, r9`).
const SYSV_ARG_REGS: [u8; 6] = [RDI, RSI, RDX, RCX, R8, R9];
/// Callee-saved register pool for non-leaf functions (`rbx, r12, r13, r14, r15`).
const CALLEE_SAVED_REGS: [u8; 5] = [RBX, R12, R13, R14, R15];

// ── x86_64 instruction encoders ─────────────────────────────────────────────

#[inline(always)]
const fn rex(w: bool, r: u8, x: u8, b: u8) -> u8 {
    0x40 | ((w as u8) << 3) | (((r >> 3) & 1) << 2) | (((x >> 3) & 1) << 1) | ((b >> 3) & 1)
}

#[inline(always)]
const fn modrm(m: u8, reg: u8, rm: u8) -> u8 {
    ((m & 3) << 6) | ((reg & 7) << 3) | (rm & 7)
}

#[inline(always)]
pub fn emit_nop(out: &mut Vec<u8>) {
    out.push(0x90);
}

#[inline(always)]
pub fn emit_ret(out: &mut Vec<u8>) {
    out.push(0xc3);
}

#[inline(always)]
pub fn emit_syscall(out: &mut Vec<u8>) {
    out.push(0x0f);
    out.push(0x05);
}

#[inline(always)]
pub fn emit_push(out: &mut Vec<u8>, reg: u8) {
    if reg >= 8 {
        out.push(0x41);
    }
    out.push(0x50 + (reg & 7));
}

#[inline(always)]
pub fn emit_pop(out: &mut Vec<u8>, reg: u8) {
    if reg >= 8 {
        out.push(0x41);
    }
    out.push(0x58 + (reg & 7));
}

#[inline(always)]
pub fn emit_mov_rr(out: &mut Vec<u8>, dst: u8, src: u8) {
    if dst == src {
        return;
    }
    out.push(rex(true, src, 0, dst));
    out.push(0x89);
    out.push(modrm(3, src, dst));
}

#[inline]
pub fn emit_mov_ri64(out: &mut Vec<u8>, dst: u8, val: i64) {
    if val == 0 {
        // xor r32, r32 (zero-extends to 64-bit, 2-3 bytes!)
        if dst >= 8 {
            out.push(rex(false, dst, 0, dst));
        }
        out.push(0x31);
        out.push(modrm(3, dst, dst));
        return;
    }
    if val > 0 && val <= u32::MAX as i64 {
        // mov r32, imm32 (zero-extends to 64-bit, 5-6 bytes!)
        if dst >= 8 {
            out.push(0x41);
        }
        out.push(0xb8 + (dst & 7));
        out.extend_from_slice(&(val as u32).to_le_bytes());
        return;
    }
    if val >= i32::MIN as i64 && val < 0 {
        // mov r64, sign-extended imm32 (7 bytes!)
        out.push(rex(true, 0, 0, dst));
        out.push(0xc7);
        out.push(modrm(3, 0, dst));
        out.extend_from_slice(&(val as i32).to_le_bytes());
        return;
    }
    // movabs r64, imm64 (10 bytes)
    out.push(rex(true, 0, 0, dst));
    out.push(0xb8 + (dst & 7));
    out.extend_from_slice(&val.to_le_bytes());
}

#[inline(always)]
pub fn emit_sub_rsp_imm32(out: &mut Vec<u8>, imm: i32) {
    out.push(0x48);
    if imm >= -128 && imm <= 127 {
        out.push(0x83);
        out.push(modrm(3, 5, RSP));
        out.push(imm as u8);
    } else {
        out.push(0x81);
        out.push(modrm(3, 5, RSP));
        out.extend_from_slice(&imm.to_le_bytes());
    }
}

#[inline(always)]
pub fn emit_add_rsp_imm32(out: &mut Vec<u8>, imm: i32) {
    out.push(0x48);
    if imm >= -128 && imm <= 127 {
        out.push(0x83);
        out.push(modrm(3, 0, RSP));
        out.push(imm as u8);
    } else {
        out.push(0x81);
        out.push(modrm(3, 0, RSP));
        out.extend_from_slice(&imm.to_le_bytes());
    }
}

/// `mov reg, [rbp + disp]`
#[inline(always)]
pub fn emit_load_rbp(out: &mut Vec<u8>, dst: u8, disp: i32) {
    out.push(rex(true, dst, 0, RBP));
    out.push(0x8b);
    if disp >= -128 && disp <= 127 {
        out.push(modrm(1, dst, RBP));
        out.push(disp as u8);
    } else {
        out.push(modrm(2, dst, RBP));
        out.extend_from_slice(&disp.to_le_bytes());
    }
}

/// `mov [rbp + disp], reg`
#[inline(always)]
pub fn emit_store_rbp(out: &mut Vec<u8>, disp: i32, src: u8) {
    out.push(rex(true, src, 0, RBP));
    out.push(0x89);
    if disp >= -128 && disp <= 127 {
        out.push(modrm(1, src, RBP));
        out.push(disp as u8);
    } else {
        out.push(modrm(2, src, RBP));
        out.extend_from_slice(&disp.to_le_bytes());
    }
}

/// `mov dst, [base + disp]` (for non-RSP/RBP base regs; handles R12/R13 safely)
#[inline(always)]
pub fn emit_load_mem(out: &mut Vec<u8>, dst: u8, base: u8, disp: i32) {
    emit_load_width(out, dst, base, disp, 64);
}

fn emit_load_width(out: &mut Vec<u8>, dst: u8, base: u8, disp: i32, width: u32) {
    out.push(rex(width == 64, dst, 0, base));
    match width {
        8 => out.extend_from_slice(&[0x0f, 0xb6]), // movzx
        16 => out.extend_from_slice(&[0x0f, 0xb7]),
        32 | 64 => out.push(0x8b),
        _ => unreachable!("invalid load width"),
    }
    let need_sib = (base & 7) == 4;
    if disp == 0 && (base & 7) != 5 {
        out.push(modrm(0, dst, base));
        if need_sib { out.push(0x24); }
    } else if disp >= -128 && disp <= 127 {
        out.push(modrm(1, dst, base));
        if need_sib { out.push(0x24); }
        out.push(disp as u8);
    } else {
        out.push(modrm(2, dst, base));
        if need_sib { out.push(0x24); }
        out.extend_from_slice(&disp.to_le_bytes());
    }
}

/// `mov [base + disp], src`
#[inline(always)]
pub fn emit_store_mem(out: &mut Vec<u8>, base: u8, disp: i32, src: u8) {
    out.push(rex(true, src, 0, base));
    out.push(0x89);
    let need_sib = (base & 7) == 4;
    if disp == 0 && (base & 7) != 5 {
        out.push(modrm(0, src, base));
        if need_sib { out.push(0x24); }
    } else if disp >= -128 && disp <= 127 {
        out.push(modrm(1, src, base));
        if need_sib { out.push(0x24); }
        out.push(disp as u8);
    } else {
        out.push(modrm(2, src, base));
        if need_sib { out.push(0x24); }
        out.extend_from_slice(&disp.to_le_bytes());
    }
}

#[inline(always)]
pub fn emit_add_rr(out: &mut Vec<u8>, dst: u8, src: u8) {
    out.push(rex(true, src, 0, dst));
    out.push(0x01);
    out.push(modrm(3, src, dst));
}

#[inline(always)]
pub fn emit_sub_rr(out: &mut Vec<u8>, dst: u8, src: u8) {
    out.push(rex(true, src, 0, dst));
    out.push(0x29);
    out.push(modrm(3, src, dst));
}

#[inline(always)]
pub fn emit_imul_rr(out: &mut Vec<u8>, dst: u8, src: u8) {
    out.push(rex(true, dst, 0, src));
    out.push(0x0f);
    out.push(0xaf);
    out.push(modrm(3, dst, src));
}

#[inline(always)]
pub fn emit_and_rr(out: &mut Vec<u8>, dst: u8, src: u8) {
    out.push(rex(true, src, 0, dst));
    out.push(0x21);
    out.push(modrm(3, src, dst));
}

#[inline(always)]
pub fn emit_or_rr(out: &mut Vec<u8>, dst: u8, src: u8) {
    out.push(rex(true, src, 0, dst));
    out.push(0x09);
    out.push(modrm(3, src, dst));
}

#[inline(always)]
pub fn emit_xor_rr(out: &mut Vec<u8>, dst: u8, src: u8) {
    out.push(rex(true, src, 0, dst));
    out.push(0x31);
    out.push(modrm(3, src, dst));
}

#[inline(always)]
pub fn emit_not_r(out: &mut Vec<u8>, dst: u8) {
    out.push(rex(true, 0, 0, dst));
    out.push(0xf7);
    out.push(modrm(3, 2, dst));
}

#[inline(always)]
pub fn emit_shl_cl(out: &mut Vec<u8>, dst: u8) {
    out.push(rex(true, 0, 0, dst));
    out.push(0xd3);
    out.push(modrm(3, 4, dst));
}

#[inline(always)]
pub fn emit_sar_cl(out: &mut Vec<u8>, dst: u8) {
    out.push(rex(true, 0, 0, dst));
    out.push(0xd3);
    out.push(modrm(3, 7, dst));
}

#[inline(always)]
pub fn emit_shr_cl(out: &mut Vec<u8>, dst: u8) {
    out.push(rex(true, 0, 0, dst));
    out.push(0xd3);
    out.push(modrm(3, 5, dst));
}

#[inline(always)]
pub fn emit_bswap32(out: &mut Vec<u8>, reg: u8) {
    if reg >= 8 {
        out.push(0x41);
    }
    out.push(0x0f);
    out.push(0xc8 + (reg & 7));
}

#[inline(always)]
pub fn emit_lea_rip_rel32(out: &mut Vec<u8>, dst: u8, rel32: i32) -> usize {
    out.push(rex(true, dst, 0, 0));
    out.push(0x8d);
    out.push(modrm(0, dst, 5)); // [rip + disp32]
    let patch_off = out.len();
    out.extend_from_slice(&rel32.to_le_bytes());
    patch_off
}

/// `movzx dst, byte [base + idx]`
#[inline(always)]
pub fn emit_load_u8_sib(out: &mut Vec<u8>, dst: u8, base: u8, idx: u8) {
    out.push(rex(true, dst, idx, base));
    out.push(0x0f);
    out.push(0xb6);
    if (base & 7) == 5 {
        out.push(modrm(1, dst, 4));
        out.push(((idx & 7) << 3) | (base & 7));
        out.push(0);
    } else {
        out.push(modrm(0, dst, 4));
        out.push(((idx & 7) << 3) | (base & 7));
    }
}

/// `mov dst32, dword [base + idx]` (zero-extends to 64-bit)
#[inline(always)]
pub fn emit_load_u32_sib(out: &mut Vec<u8>, dst: u8, base: u8, idx: u8) {
    if dst >= 8 || idx >= 8 || base >= 8 {
        out.push(rex(false, dst, idx, base));
    }
    out.push(0x8b);
    if (base & 7) == 5 {
        out.push(modrm(1, dst, 4));
        out.push(((idx & 7) << 3) | (base & 7));
        out.push(0);
    } else {
        out.push(modrm(0, dst, 4));
        out.push(((idx & 7) << 3) | (base & 7));
    }
}

/// `mov dst, qword [base + idx]`
#[inline(always)]
pub fn emit_load_u64_sib(out: &mut Vec<u8>, dst: u8, base: u8, idx: u8) {
    out.push(rex(true, dst, idx, base));
    out.push(0x8b);
    if (base & 7) == 5 {
        out.push(modrm(1, dst, 4));
        out.push(((idx & 7) << 3) | (base & 7));
        out.push(0);
    } else {
        out.push(modrm(0, dst, 4));
        out.push(((idx & 7) << 3) | (base & 7));
    }
}

/// `mov byte [base + idx], src8`
#[inline(always)]
pub fn emit_store_u8_sib(out: &mut Vec<u8>, base: u8, idx: u8, src: u8) {
    // Always emit REX so spl/bpl/sil/dil/r8b..r15b encode properly!
    out.push(rex(false, src, idx, base));
    out.push(0x88);
    if (base & 7) == 5 {
        out.push(modrm(1, src, 4));
        out.push(((idx & 7) << 3) | (base & 7));
        out.push(0);
    } else {
        out.push(modrm(0, src, 4));
        out.push(((idx & 7) << 3) | (base & 7));
    }
}

/// `mov dword [base + idx], src32`
#[inline(always)]
pub fn emit_store_u32_sib(out: &mut Vec<u8>, base: u8, idx: u8, src: u8) {
    if src >= 8 || idx >= 8 || base >= 8 {
        out.push(rex(false, src, idx, base));
    }
    out.push(0x89);
    if (base & 7) == 5 {
        out.push(modrm(1, src, 4));
        out.push(((idx & 7) << 3) | (base & 7));
        out.push(0);
    } else {
        out.push(modrm(0, src, 4));
        out.push(((idx & 7) << 3) | (base & 7));
    }
}

/// `mov qword [base + idx], src`
#[inline(always)]
pub fn emit_store_u64_sib(out: &mut Vec<u8>, base: u8, idx: u8, src: u8) {
    out.push(rex(true, src, idx, base));
    out.push(0x89);
    if (base & 7) == 5 {
        out.push(modrm(1, src, 4));
        out.push(((idx & 7) << 3) | (base & 7));
        out.push(0);
    } else {
        out.push(modrm(0, src, 4));
        out.push(((idx & 7) << 3) | (base & 7));
    }
}

#[inline(always)]
pub fn emit_neg_r(out: &mut Vec<u8>, dst: u8) {
    out.push(rex(true, 0, 0, dst));
    out.push(0xf7);
    out.push(modrm(3, 3, dst));
}

#[inline(always)]
pub fn emit_cmp_rr(out: &mut Vec<u8>, lhs: u8, rhs: u8) {
    out.push(rex(true, rhs, 0, lhs));
    out.push(0x39);
    out.push(modrm(3, rhs, lhs));
}

#[inline(always)]
pub fn emit_setcc_zx(out: &mut Vec<u8>, dst: u8, cc_opcode: u8) {
    // setcc al ; movzx dst, al
    out.push(0x0f);
    out.push(cc_opcode);
    out.push(0xc0);
    out.push(rex(true, dst, 0, RAX));
    out.push(0x0f);
    out.push(0xb6);
    out.push(modrm(3, dst, RAX));
}

pub const CC_E: u8 = 0x94;
pub const CC_NE: u8 = 0x95;
pub const CC_L: u8 = 0x9c;
pub const CC_LE: u8 = 0x9e;
pub const CC_G: u8 = 0x9f;
pub const CC_GE: u8 = 0x9d;
pub const CC_B: u8 = 0x92;
pub const CC_BE: u8 = 0x96;
pub const CC_A: u8 = 0x97;
pub const CC_AE: u8 = 0x93;

pub const X86_RELOC_CALL_DEF: u8 = 0;
pub const X86_RELOC_RT_CALL: u8 = 1;
pub const X86_RELOC_RODATA_RIP: u8 = 2;
pub const X86_RELOC_FN_RIP: u8 = 3;

#[inline(always)]
pub fn emit_call_rel32(out: &mut Vec<u8>, rel32: i32) -> usize {
    out.push(0xe8);
    let patch_off = out.len();
    out.extend_from_slice(&rel32.to_le_bytes());
    patch_off
}

#[inline(always)]
pub fn emit_call_reg(out: &mut Vec<u8>, reg: u8) {
    if reg >= 8 {
        out.push(0x41);
    }
    out.push(0xff);
    out.push(modrm(3, 2, reg));
}

#[inline(always)]
pub fn emit_jmp_rel32(out: &mut Vec<u8>) -> usize {
    out.push(0xe9);
    let patch_off = out.len();
    out.extend_from_slice(&0i32.to_le_bytes());
    patch_off
}

#[inline(always)]
pub fn emit_test_jz_rel32(out: &mut Vec<u8>, reg: u8) -> usize {
    out.push(rex(true, reg, 0, reg));
    out.push(0x85);
    out.push(modrm(3, reg, reg));
    out.push(0x0f);
    out.push(0x84);
    let patch_off = out.len();
    out.extend_from_slice(&0i32.to_le_bytes());
    patch_off
}

// ── X86CodeSlab & Relocations ───────────────────────────────────────────────

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct X86Reloc {
    pub patch_byte_off: u32, // offset of 4-byte rel32 inside `bytes`
    pub target_def_id: u32,
    pub kind: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct EmittedX86Fn {
    pub def_id: u32,
    pub mod_id: u32,
    pub name_hash: u64,
    pub byte_offset: u32,
    pub byte_len: u32,
    pub arity: u16,
    pub is_leaf: u8,
}

pub struct X86CodeSlab {
    pub bytes: Vec<u8>,
    pub fns: Vec<EmittedX86Fn>,
    pub relocs: Vec<X86Reloc>,
    pub resolved_call_count: usize,
    pub codegen_ms: f64,
    pub merge_reloc_ms: f64,
}

struct LocalX86Chunk {
    bytes: Vec<u8>,
    fns: Vec<EmittedX86Fn>,
    relocs: Vec<X86Reloc>,
}

fn emit_fn_x86_64(
    ir: &IrSlab,
    fm: IrFnMeta,
    standalone: bool,
    out: &mut Vec<u8>,
    relocs: &mut Vec<X86Reloc>,
    label_pos: &mut Vec<u32>,
    fixups: &mut Vec<(usize, u32)>,
    pending_args: &mut Vec<(u32, u32)>,
    ra_scratch: &mut RegAllocScratch,
) {
    // 16-byte align function entry
    while (out.len() & 15) != 0 {
        emit_nop(out);
    }

    let inst_start = fm.inst_start as usize;
    let inst_end = inst_start + fm.inst_len as usize;

    // Run LLVM `RAGreedy` register allocation + `StackSlotColoring` + constant rematerialization!
    allocate_greedy_x86_64_in_place(ir, fm, ra_scratch);
    let locs = &ra_scratch.locs;
    let save_count = ra_scratch.used_callee_pair_count.min(CALLEE_SAVED_REGS.len());
    let spill_count = ra_scratch.num_spill_slots as usize;

    let has_call = ir.op[inst_start..inst_end].iter().enumerate().any(|(k, &op)| {
        matches!(
            op,
            IR_CALL_DIRECT
                | IR_CALL_DIRECT_N
                | IR_CALL_INDIRECT
                | IR_CALL_INDIRECT_N
                | IR_CALL_RT
                | IR_ALLOC_CLOSURE
                | IR_RC_DUP
                | IR_RC_DROP
                | IR_CALL_EXTERN
        ) || (op == IR_ALLOC_OBJ && ir.src_b[inst_start + k] > 0)
            || (!standalone && op == IR_LOAD_TAG)
    });
    let need_frame = has_call || save_count > 0 || spill_count > 0 || fm.arity > 6;

    // SysV AMD64 alignment: on entry RSP % 16 == 8.
    // After `push rbp` (8B) -> RSP % 16 == 0.
    // Below rbp: `save_count * 8` bytes of pushed callee-saved regs + `spill_count * 8` bytes of spill slots.
    let saved_bytes = save_count * 8;
    let spill_bytes = spill_count * 8;
    let sub_rsp = if !need_frame {
        0
    } else {
        let total = saved_bytes + spill_bytes;
        let aligned = (total + 15) & !15;
        (aligned - saved_bytes) as i32
    };

    if need_frame {
        emit_push(out, RBP);
        emit_mov_rr(out, RBP, RSP);
        for k in 0..save_count {
            emit_push(out, CALLEE_SAVED_REGS[k]);
        }
        if sub_rsp > 0 {
            emit_sub_rsp_imm32(out, sub_rsp);
        }
    }

    #[inline(always)]
    fn spill_disp(slot: u32, saved_bytes: usize) -> i32 {
        -((saved_bytes + ((slot as usize) + 1) * 8) as i32)
    }

    #[inline(always)]
    fn load_vreg(v: u32, scratch: u8, locs: &[VRegLoc], saved_bytes: usize, out: &mut Vec<u8>) -> u8 {
        match locs.get(v as usize).copied().unwrap_or(VRegLoc::Dead) {
            VRegLoc::Reg(r) => r,
            VRegLoc::Remat(val) => {
                emit_mov_ri64(out, scratch, val);
                scratch
            }
            VRegLoc::Spill(slot) => {
                emit_load_rbp(out, scratch, spill_disp(slot, saved_bytes));
                scratch
            }
            VRegLoc::Dead => {
                emit_mov_ri64(out, scratch, 0);
                scratch
            }
        }
    }

    #[inline(always)]
    fn dst_reg(v: u32, locs: &[VRegLoc]) -> u8 {
        match locs.get(v as usize).copied().unwrap_or(VRegLoc::Dead) {
            VRegLoc::Reg(r) => r,
            _ => RAX,
        }
    }

    #[inline(always)]
    fn store_dst(v: u32, reg: u8, locs: &[VRegLoc], saved_bytes: usize, out: &mut Vec<u8>) {
        if let Some(VRegLoc::Spill(slot)) = locs.get(v as usize).copied() {
            emit_store_rbp(out, spill_disp(slot, saved_bytes), reg);
        }
    }

    // Materialize queued `IR_ARG` values into SysV AMD64 registers (`rdi,rsi,rdx,rcx,r8,r9`)
    // and optional 16-byte-aligned stack args (`arg_idx >= 6`). Returns stack bytes pushed.
    let flush_pending_args = |pending: &mut Vec<(u32, u32)>, out: &mut Vec<u8>| -> i32 {
        if pending.is_empty() {
            return 0;
        }
        pending.sort_unstable_by_key(|&(idx, _)| idx);
        let max_idx = pending.last().map(|&(idx, _)| idx as usize).unwrap_or(0);
        let stack_args = if max_idx >= 6 { max_idx - 5 } else { 0 };
        let pad_bytes = if (stack_args & 1) == 1 { 8 } else { 0 };
        let stack_bytes = (stack_args * 8 + pad_bytes) as i32;
        if pad_bytes > 0 {
            emit_sub_rsp_imm32(out, 8);
        }
        // Push stack args (>= 6) in reverse order so arg 6 sits at `[rsp]`, arg 7 at `[rsp+8]`, ...
        for &(idx, v) in pending.iter().rev() {
            if idx >= 6 {
                let r = load_vreg(v, RAX, locs, saved_bytes, out);
                emit_push(out, r);
            }
        }
        // Stage args 4 and 5 (`r8`, `r9`) through `rax`/`r11` first so caller-saved `r8`/`r9`
        // vregs cannot clobber each other!
        let mut has_arg4 = false;
        let mut has_arg5 = false;
        for &(idx, v) in pending.iter() {
            if idx == 4 {
                let r = load_vreg(v, RAX, locs, saved_bytes, out);
                emit_mov_rr(out, RAX, r);
                has_arg4 = true;
            } else if idx == 5 {
                let r = load_vreg(v, R11, locs, saved_bytes, out);
                emit_mov_rr(out, R11, r);
                has_arg5 = true;
            }
        }
        // Load args 0..3 (`rdi, rsi, rdx, rcx`) — none of these are in `RAGreedy`'s pool!
        for &(idx, v) in pending.iter() {
            if idx < 4 {
                let preg = SYSV_ARG_REGS[idx as usize];
                let r = load_vreg(v, preg, locs, saved_bytes, out);
                emit_mov_rr(out, preg, r);
            }
        }
        if has_arg4 {
            emit_mov_rr(out, R8, RAX);
        }
        if has_arg5 {
            emit_mov_rr(out, R9, R11);
        }
        pending.clear();
        stack_bytes
    };

    label_pos.clear();
    fixups.clear();
    pending_args.clear();

    for i in inst_start..inst_end {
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
                        emit_mov_ri64(out, rd, imm);
                        store_dst(dst, rd, locs, saved_bytes, out);
                    }
                }
            }
            IR_CONST_STR => {
                if !matches!(locs.get(dst as usize).copied(), None | Some(VRegLoc::Dead)) {
                    let rd = dst_reg(dst, locs);
                    if standalone {
                        let po = emit_lea_rip_rel32(out, rd, 0) as u32;
                        relocs.push(X86Reloc {
                            patch_byte_off: po,
                            target_def_id: sa,
                            kind: X86_RELOC_RODATA_RIP,
                        });
                    } else {
                        emit_mov_ri64(out, rd, sa as i64);
                    }
                    store_dst(dst, rd, locs, saved_bytes, out);
                }
            }
            IR_GLOBAL_ADDR => {
                if !matches!(locs.get(dst as usize).copied(), None | Some(VRegLoc::Dead)) {
                    let rd = dst_reg(dst, locs);
                    if standalone && sa != u32::MAX {
                        let po = emit_lea_rip_rel32(out, rd, 0) as u32;
                        relocs.push(X86Reloc {
                            patch_byte_off: po,
                            target_def_id: sa,
                            kind: X86_RELOC_FN_RIP,
                        });
                    } else {
                        emit_mov_ri64(out, rd, sa as i64);
                    }
                    store_dst(dst, rd, locs, saved_bytes, out);
                }
            }
            IR_ALLOC_OBJ => {
                let rd = dst_reg(dst, locs);
                if sb == 0 {
                    emit_mov_ri64(out, rd, sa as i64);
                } else if standalone {
                    emit_mov_ri64(out, RDI, (sb as i64) * 8);
                    emit_mov_ri64(out, RSI, sa as i64);
                    emit_mov_ri64(out, RDX, 0);
                    let po = emit_call_rel32(out, 0) as u32;
                    relocs.push(X86Reloc {
                        patch_byte_off: po,
                        target_def_id: RT_ALLOC_CTOR as u32,
                        kind: X86_RELOC_RT_CALL,
                    });
                    emit_mov_rr(out, rd, RAX);
                } else {
                    // SysV AMD64: rdi = size, rsi = tag, rdx = ptr_mask
                    emit_mov_ri64(out, RDI, (sb as i64) * 8);
                    emit_mov_ri64(out, RSI, sa as i64);
                    emit_mov_ri64(out, RDX, 0);
                    emit_mov_ri64(out, RAX, stage4_alloc_ctor as *const () as i64);
                    emit_call_reg(out, RAX);
                    emit_mov_rr(out, rd, RAX);
                }
                store_dst(dst, rd, locs, saved_bytes, out);
            }
            IR_ALLOC_CLOSURE => {
                let rf = load_vreg(sa, RDI, locs, saved_bytes, out);
                emit_mov_rr(out, RDI, rf);
                if standalone {
                    emit_mov_ri64(out, RSI, 1);
                    emit_mov_ri64(out, RDX, sb as i64);
                    emit_mov_ri64(out, RCX, 0);
                    let po = emit_call_rel32(out, 0) as u32;
                    relocs.push(X86Reloc {
                        patch_byte_off: po,
                        target_def_id: RT_ALLOC_CLOSURE as u32,
                        kind: X86_RELOC_RT_CALL,
                    });
                } else {
                    emit_mov_ri64(out, RSI, 1);
                    emit_mov_ri64(out, RDX, sb as i64);
                    emit_mov_ri64(out, RCX, 0);
                    emit_mov_ri64(out, RAX, stage4_alloc_closure as *const () as i64);
                    emit_call_reg(out, RAX);
                }
                let rd = dst_reg(dst, locs);
                emit_mov_rr(out, rd, RAX);
                store_dst(dst, rd, locs, saved_bytes, out);
            }
            IR_LOAD_TAG => {
                let ro = load_vreg(sa, RDI, locs, saved_bytes, out);
                let rd = dst_reg(dst, locs);
                if standalone {
                    // Tagged pointers: if `ro < 4096` (unboxed nullary tag), tag = ro; else `[ro - 8]`.
                    emit_mov_rr(out, RAX, ro);
                    emit_mov_ri64(out, R11, 4096);
                    emit_cmp_rr(out, RAX, R11);
                    // jb .done (+4 bytes for `mov rax, [rax - 8]`)
                    out.push(0x72);
                    out.push(0x04);
                    emit_load_mem(out, RAX, RAX, -8);
                    emit_mov_rr(out, rd, RAX);
                } else {
                    emit_mov_rr(out, RDI, ro);
                    emit_mov_ri64(out, RAX, stage4_load_tag as *const () as i64);
                    emit_call_reg(out, RAX);
                    emit_mov_rr(out, rd, RAX);
                }
                store_dst(dst, rd, locs, saved_bytes, out);
            }
            IR_RC_DUP => {
                if !standalone {
                    let ro = load_vreg(sa, RDI, locs, saved_bytes, out);
                    emit_mov_rr(out, RDI, ro);
                    emit_mov_ri64(out, RAX, stage4_rc_dup as *const () as i64);
                    emit_call_reg(out, RAX);
                }
            }
            IR_RC_DROP => {
                if !standalone {
                    let ro = load_vreg(sa, RDI, locs, saved_bytes, out);
                    emit_mov_rr(out, RDI, ro);
                    emit_mov_ri64(out, RAX, stage4_rc_drop as *const () as i64);
                    emit_call_reg(out, RAX);
                }
            }
            IR_PARAM => {
                if !matches!(locs.get(dst as usize).copied(), None | Some(VRegLoc::Dead)) {
                    let rd = dst_reg(dst, locs);
                    if (sa as usize) < 6 {
                        let preg = SYSV_ARG_REGS[sa as usize];
                        emit_mov_rr(out, rd, preg);
                    } else {
                        let disp = 16 + ((sa as i32) - 6) * 8;
                        emit_load_rbp(out, rd, disp);
                    }
                    store_dst(dst, rd, locs, saved_bytes, out);
                }
            }
            IR_ARG => {
                pending_args.push((dst, sa));
            }
            IR_MOV => {
                if !matches!(locs.get(dst as usize).copied(), None | Some(VRegLoc::Dead)) {
                    let rd = dst_reg(dst, locs);
                    let rs = load_vreg(sa, rd, locs, saved_bytes, out);
                    emit_mov_rr(out, rd, rs);
                    store_dst(dst, rd, locs, saved_bytes, out);
                }
            }
            IR_ADD | IR_SUB | IR_MUL | IR_AND | IR_OR | IR_BIT_AND | IR_BIT_OR | IR_BIT_XOR => {
                let ra = load_vreg(sa, RAX, locs, saved_bytes, out);
                let rb = load_vreg(sb, R11, locs, saved_bytes, out);
                let rd = dst_reg(dst, locs);
                let tmp = if rd == rb && rd != ra { RAX } else { rd };
                emit_mov_rr(out, tmp, ra);
                match op {
                    IR_ADD => emit_add_rr(out, tmp, rb),
                    IR_SUB => emit_sub_rr(out, tmp, rb),
                    IR_MUL => emit_imul_rr(out, tmp, rb),
                    IR_AND | IR_BIT_AND => emit_and_rr(out, tmp, rb),
                    IR_OR | IR_BIT_OR => emit_or_rr(out, tmp, rb),
                    _ => emit_xor_rr(out, tmp, rb),
                }
                emit_mov_rr(out, rd, tmp);
                store_dst(dst, rd, locs, saved_bytes, out);
            }
            IR_SHL | IR_SHR | IR_ASHR => {
                let ra = load_vreg(sa, RAX, locs, saved_bytes, out);
                let rb = load_vreg(sb, RCX, locs, saved_bytes, out);
                emit_mov_rr(out, RAX, ra);
                emit_mov_rr(out, RCX, rb);
                if op == IR_SHL {
                    emit_shl_cl(out, RAX);
                } else if op == IR_ASHR {
                    emit_sar_cl(out, RAX);
                } else {
                    emit_shr_cl(out, RAX);
                }
                let rd = dst_reg(dst, locs);
                emit_mov_rr(out, rd, RAX);
                store_dst(dst, rd, locs, saved_bytes, out);
            }
            IR_DIV | IR_MOD | IR_UDIV | IR_UMOD => {
                let ra = load_vreg(sa, RAX, locs, saved_bytes, out);
                let rb = load_vreg(sb, R11, locs, saved_bytes, out);
                emit_mov_rr(out, RAX, ra);
                emit_mov_rr(out, R11, rb);
                if op == IR_DIV || op == IR_MOD {
                    // CQO (48 99): sign-extend RAX into RDX:RAX
                    out.push(0x48);
                    out.push(0x99);
                    // IDIV R11
                    out.push(rex(true, 0, 0, R11));
                    out.push(0xf7);
                    out.push(modrm(3, 7, R11));
                } else {
                    // XOR EDX, EDX
                    emit_mov_ri64(out, RDX, 0);
                    // DIV R11
                    out.push(rex(true, 0, 0, R11));
                    out.push(0xf7);
                    out.push(modrm(3, 6, R11));
                }
                let rd = dst_reg(dst, locs);
                emit_mov_rr(out, rd, if op == IR_DIV || op == IR_UDIV { RAX } else { RDX });
                store_dst(dst, rd, locs, saved_bytes, out);
            }
            IR_NEG => {
                let ra = load_vreg(sa, RAX, locs, saved_bytes, out);
                let rd = dst_reg(dst, locs);
                emit_mov_rr(out, rd, ra);
                emit_neg_r(out, rd);
                store_dst(dst, rd, locs, saved_bytes, out);
            }
            IR_NOT => {
                let ra = load_vreg(sa, RAX, locs, saved_bytes, out);
                emit_mov_ri64(out, R11, 0);
                emit_cmp_rr(out, ra, R11);
                let rd = dst_reg(dst, locs);
                emit_setcc_zx(out, rd, CC_E);
                store_dst(dst, rd, locs, saved_bytes, out);
            }
            IR_BNOT => {
                let ra = load_vreg(sa, RAX, locs, saved_bytes, out);
                let rd = dst_reg(dst, locs);
                emit_mov_rr(out, rd, ra);
                emit_not_r(out, rd);
                store_dst(dst, rd, locs, saved_bytes, out);
            }
            IR_CMP_EQ | IR_CMP_NE | IR_CMP_LT | IR_CMP_LE | IR_CMP_GT | IR_CMP_GE
            | IR_CMP_ULT | IR_CMP_ULE | IR_CMP_UGT | IR_CMP_UGE => {
                let ra = load_vreg(sa, RAX, locs, saved_bytes, out);
                let rb = load_vreg(sb, R11, locs, saved_bytes, out);
                let rd = dst_reg(dst, locs);
                emit_cmp_rr(out, ra, rb);
                let cc = match op {
                    IR_CMP_EQ => CC_E,
                    IR_CMP_NE => CC_NE,
                    IR_CMP_LT => CC_L,
                    IR_CMP_LE => CC_LE,
                    IR_CMP_GT => CC_G,
                    IR_CMP_GE => CC_GE,
                    IR_CMP_ULT => CC_B,
                    IR_CMP_ULE => CC_BE,
                    IR_CMP_UGT => CC_A,
                    _ => CC_AE,
                };
                emit_setcc_zx(out, rd, cc);
                store_dst(dst, rd, locs, saved_bytes, out);
            }
            IR_CALL_DIRECT => {
                if sb != NO_VREG {
                    let ra = load_vreg(sb, RDI, locs, saved_bytes, out);
                    emit_mov_rr(out, RDI, ra);
                }
                let patch_off = emit_call_rel32(out, 0) as u32;
                if sa != u32::MAX {
                    relocs.push(X86Reloc {
                        patch_byte_off: patch_off,
                        target_def_id: sa,
                        kind: X86_RELOC_CALL_DEF,
                    });
                }
                let rd = dst_reg(dst, locs);
                emit_mov_rr(out, rd, RAX);
                store_dst(dst, rd, locs, saved_bytes, out);
            }
            IR_CALL_DIRECT_N => {
                let pushed = flush_pending_args(pending_args, out);
                let patch_off = emit_call_rel32(out, 0) as u32;
                if sa != u32::MAX {
                    relocs.push(X86Reloc {
                        patch_byte_off: patch_off,
                        target_def_id: sa,
                        kind: X86_RELOC_CALL_DEF,
                    });
                }
                if pushed > 0 {
                    emit_add_rsp_imm32(out, pushed);
                }
                let rd = dst_reg(dst, locs);
                emit_mov_rr(out, rd, RAX);
                store_dst(dst, rd, locs, saved_bytes, out);
            }
            IR_CALL_INDIRECT => {
                if sb != NO_VREG {
                    let ra = load_vreg(sb, RDI, locs, saved_bytes, out);
                    emit_mov_rr(out, RDI, ra);
                }
                let rf = load_vreg(sa, RAX, locs, saved_bytes, out);
                emit_call_reg(out, rf);
                let rd = dst_reg(dst, locs);
                emit_mov_rr(out, rd, RAX);
                store_dst(dst, rd, locs, saved_bytes, out);
            }
            IR_CALL_INDIRECT_N => {
                let pushed = flush_pending_args(pending_args, out);
                // Closure struct: `[rf + 0] = code_ptr`, `[rf + 8] = n_caps`, `[rf + 16..] = caps`.
                // Pass closure env in `r11` (matching `IR_LOAD_FIELD` or direct fn ptr when non-closure)
                let rf = load_vreg(sa, RAX, locs, saved_bytes, out);
                emit_load_mem(out, RAX, rf, 0);
                emit_call_reg(out, RAX);
                if pushed > 0 {
                    emit_add_rsp_imm32(out, pushed);
                }
                let rd = dst_reg(dst, locs);
                emit_mov_rr(out, rd, RAX);
                store_dst(dst, rd, locs, saved_bytes, out);
            }
            IR_CALL_RT => {
                let rt_id = sa as u16;
                let pushed = flush_pending_args(pending_args, out);
                let rd = dst_reg(dst, locs);
                match rt_id {
                    crate::runtime_abi::RT_TRAP => out.extend_from_slice(&[0x0f, 0x0b]), // ud2
                    RT_BUF_LEN => {
                        emit_load_mem(out, rd, RDI, 8);
                    }
                    RT_BUF_DATA => {
                        emit_load_mem(out, rd, RDI, 0);
                    }
                    RT_BUF_GET_U8 => {
                        emit_load_mem(out, RAX, RDI, 0);
                        emit_load_u8_sib(out, rd, RAX, RSI);
                    }
                    RT_BUF_GET_U32 => {
                        emit_load_mem(out, RAX, RDI, 0);
                        emit_load_u32_sib(out, rd, RAX, RSI);
                    }
                    RT_BUF_GET_U64 => {
                        emit_load_mem(out, RAX, RDI, 0);
                        emit_load_u64_sib(out, rd, RAX, RSI);
                    }
                    RT_BUF_SET_U8 => {
                        emit_load_mem(out, RAX, RDI, 0);
                        emit_store_u8_sib(out, RAX, RSI, RDX);
                        emit_mov_rr(out, rd, RDI);
                    }
                    RT_BUF_SET_U32 => {
                        emit_load_mem(out, RAX, RDI, 0);
                        emit_store_u32_sib(out, RAX, RSI, RDX);
                        emit_mov_rr(out, rd, RDI);
                    }
                    RT_BUF_SET_U32_BE => {
                        emit_load_mem(out, RAX, RDI, 0);
                        emit_mov_rr(out, R11, RDX);
                        emit_bswap32(out, R11);
                        emit_store_u32_sib(out, RAX, RSI, R11);
                        emit_mov_rr(out, rd, RDI);
                    }
                    RT_BUF_SET_U64 => {
                        emit_load_mem(out, RAX, RDI, 0);
                        emit_store_u64_sib(out, RAX, RSI, RDX);
                        emit_mov_rr(out, rd, RDI);
                    }
                    _ => {
                        let po = emit_call_rel32(out, 0) as u32;
                        relocs.push(X86Reloc {
                            patch_byte_off: po,
                            target_def_id: sa,
                            kind: X86_RELOC_RT_CALL,
                        });
                        emit_mov_rr(out, rd, RAX);
                    }
                }
                if pushed > 0 {
                    emit_add_rsp_imm32(out, pushed);
                }
                store_dst(dst, rd, locs, saved_bytes, out);
            }
            IR_LOAD_FIELD | IR_LOAD_RAW => {
                let ro = load_vreg(sa, RAX, locs, saved_bytes, out);
                let rd = dst_reg(dst, locs);
                if op == IR_LOAD_RAW {
                    emit_load_width(out, rd, ro, 0, sb);
                } else {
                    emit_load_mem(out, rd, ro, (sb as i32).wrapping_mul(8));
                }
                store_dst(dst, rd, locs, saved_bytes, out);
            }
            IR_STORE_FIELD => {
                let ro = load_vreg(dst, RAX, locs, saved_bytes, out);
                let rv = load_vreg(sa, R11, locs, saved_bytes, out);
                emit_store_mem(out, ro, (sb as i32).wrapping_mul(8), rv);
            }
            IR_LABEL => {
                let lid = dst as usize;
                if lid >= label_pos.len() {
                    label_pos.resize(lid + 1, u32::MAX);
                }
                label_pos[lid] = out.len() as u32;
            }
            IR_BR => {
                let patch = emit_jmp_rel32(out);
                fixups.push((patch, dst));
            }
            IR_BR_IF_ZERO => {
                let rc = load_vreg(sa, RAX, locs, saved_bytes, out);
                let patch = emit_test_jz_rel32(out, rc);
                fixups.push((patch, dst));
            }
            IR_RET => {
                if sa != NO_VREG {
                    let rv = load_vreg(sa, RAX, locs, saved_bytes, out);
                    emit_mov_rr(out, RAX, rv);
                } else {
                    emit_mov_ri64(out, RAX, 0);
                }
                if need_frame {
                    if sub_rsp > 0 {
                        emit_add_rsp_imm32(out, sub_rsp);
                    }
                    for k in (0..save_count).rev() {
                        emit_pop(out, CALLEE_SAVED_REGS[k]);
                    }
                    emit_pop(out, RBP);
                }
                emit_ret(out);
            }
            _ => {}
        }
    }

    // Patch all intra-function `jmp` / `jz` rel32 offsets!
    for &(patch_off, lid) in fixups.iter() {
        if (lid as usize) < label_pos.len() {
            let target = label_pos[lid as usize];
            if target != u32::MAX {
                let next_rip = (patch_off + 4) as i64;
                let rel = (target as i64 - next_rip) as i32;
                out[patch_off..patch_off + 4].copy_from_slice(&rel.to_le_bytes());
            }
        }
    }
}

/// Phase 5C end-to-end: compile ALL ~30k functions in `IrSlab` directly to native
/// Linux x86_64 machine code across all cores using LLVM `RAGreedy` + resolve all `call rel32` relocations!
pub fn compile_x86_64_parallel(ir: &IrSlab, total_defs: usize) -> X86CodeSlab {
    compile_x86_64_with_mode(ir, total_defs, false)
}

/// Standalone Linux x86_64 ELF64 codegen (`RIP`-relative rodata/fn relocs + embedded runtime stubs).
pub fn compile_x86_64_standalone(ir: &IrSlab, total_defs: usize) -> X86CodeSlab {
    compile_x86_64_with_mode(ir, total_defs, true)
}

fn compile_x86_64_with_mode(ir: &IrSlab, total_defs: usize, standalone: bool) -> X86CodeSlab {
    let t_cg = Instant::now();
    let total_fns = ir.fns.len();
    let num_groups = 72usize.min(total_fns.max(1));
    let fns_per_group = (total_fns + num_groups - 1) / num_groups;

    let chunks: Vec<LocalX86Chunk> = (0..num_groups)
        .into_par_iter()
        .map(|g| {
            let f0 = g * fns_per_group;
            let f1 = ((g + 1) * fns_per_group).min(total_fns);
            if f0 >= f1 {
                return LocalX86Chunk {
                    bytes: Vec::new(),
                    fns: Vec::new(),
                    relocs: Vec::new(),
                };
            }
            let est_insts: usize = ir.fns[f0..f1].iter().map(|f| f.inst_len as usize).sum();
            let mut bytes = Vec::with_capacity(est_insts * 8 + (f1 - f0) * 16);
            let mut fns = Vec::with_capacity(f1 - f0);
            let mut relocs = Vec::with_capacity(est_insts / 6);
            let mut label_pos = Vec::with_capacity(32);
            let mut fixups = Vec::with_capacity(32);
            let mut pending_args = Vec::with_capacity(16);
            let mut ra_scratch = RegAllocScratch::new();

            for i in f0..f1 {
                let fm = ir.fns[i];
                while (bytes.len() & 15) != 0 {
                    emit_nop(&mut bytes);
                }
                let start_b = bytes.len() as u32;
                emit_fn_x86_64(
                    ir,
                    fm,
                    standalone,
                    &mut bytes,
                    &mut relocs,
                    &mut label_pos,
                    &mut fixups,
                    &mut pending_args,
                    &mut ra_scratch,
                );
                let len_b = (bytes.len() as u32) - start_b;
                fns.push(EmittedX86Fn {
                    def_id: fm.def_id,
                    mod_id: fm.mod_id,
                    name_hash: fm.name_hash,
                    byte_offset: start_b,
                    byte_len: len_b,
                    arity: fm.arity,
                    is_leaf: fm.is_leaf,
                });
            }
            while (bytes.len() & 15) != 0 {
                emit_nop(&mut bytes);
            }
            LocalX86Chunk { bytes, fns, relocs }
        })
        .collect();
    let codegen_ms = t_cg.elapsed().as_secs_f64() * 1000.0;

    let t_mr = Instant::now();
    let mut byte_bases = Vec::with_capacity(chunks.len());
    let mut fn_bases = Vec::with_capacity(chunks.len());
    let mut rel_bases = Vec::with_capacity(chunks.len());
    let mut total_bytes = 0usize;
    let mut total_fns_out = 0usize;
    let mut total_relocs = 0usize;
    for ch in &chunks {
        byte_bases.push(total_bytes as u32);
        fn_bases.push(total_fns_out);
        rel_bases.push(total_relocs);
        total_bytes += ch.bytes.len();
        total_fns_out += ch.fns.len();
        total_relocs += ch.relocs.len();
    }

    let mut bytes: Vec<u8> = Vec::with_capacity(total_bytes);
    let mut fns: Vec<EmittedX86Fn> = Vec::with_capacity(total_fns_out);
    let mut relocs: Vec<X86Reloc> = Vec::with_capacity(total_relocs);
    unsafe {
        bytes.set_len(total_bytes);
        fns.set_len(total_fns_out);
        relocs.set_len(total_relocs);
    }

    let pb = bytes.as_mut_ptr() as usize;
    let pf = fns.as_mut_ptr() as usize;
    let pr = relocs.as_mut_ptr() as usize;

    chunks.par_iter().enumerate().for_each(|(i, ch)| {
        let bb = byte_bases[i];
        let fb = fn_bases[i];
        let rb = rel_bases[i];
        if !ch.bytes.is_empty() {
            unsafe {
                std::ptr::copy_nonoverlapping(
                    ch.bytes.as_ptr(),
                    (pb as *mut u8).add(bb as usize),
                    ch.bytes.len(),
                );
            }
        }
        for (k, f) in ch.fns.iter().enumerate() {
            let mut ef = *f;
            ef.byte_offset += bb;
            unsafe {
                *(pf as *mut EmittedX86Fn).add(fb + k) = ef;
            }
        }
        for (k, r) in ch.relocs.iter().enumerate() {
            let mut nr = *r;
            nr.patch_byte_off += bb;
            unsafe {
                *(pr as *mut X86Reloc).add(rb + k) = nr;
            }
        }
    });

    let mut def_to_byte = vec![u32::MAX; total_defs.max(1)];
    for f in &fns {
        if (f.def_id as usize) < def_to_byte.len() {
            def_to_byte[f.def_id as usize] = f.byte_offset;
        }
    }

    let bytes_addr = bytes.as_mut_ptr() as usize;
    let resolved_call_count: usize = relocs
        .par_iter()
        .map(|r| {
            if (r.kind == X86_RELOC_CALL_DEF || r.kind == X86_RELOC_FN_RIP)
                && (r.target_def_id as usize) < def_to_byte.len()
            {
                let target_b = def_to_byte[r.target_def_id as usize];
                if target_b != u32::MAX {
                    let next_rip = (r.patch_byte_off as i64) + 4;
                    let rel = (target_b as i64 - next_rip) as i32;
                    let le = rel.to_le_bytes();
                    unsafe {
                        std::ptr::copy_nonoverlapping(
                            le.as_ptr(),
                            (bytes_addr as *mut u8).add(r.patch_byte_off as usize),
                            4,
                        );
                    }
                    return 1usize;
                }
            }
            0usize
        })
        .sum();
    let merge_reloc_ms = t_mr.elapsed().as_secs_f64() * 1000.0;

    X86CodeSlab {
        bytes,
        fns,
        relocs,
        resolved_call_count,
        codegen_ms,
        merge_reloc_ms,
    }
}
