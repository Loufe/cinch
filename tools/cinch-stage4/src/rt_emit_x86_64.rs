//! Built-in Self-Contained Static Linux x86-64 Syscall Runtime Emitter.
//!
//! Emits compact, zero-dependency x86-64 Linux machine code using raw kernel `syscall`
//! instructions (`mmap`, `openat`, `read`, `write`, `close`, `fstat`, `chmod`,
//! `clock_gettime`, `clone`, `futex`, `exit_group`) — ZERO `libc`, ZERO `ld.so`,
//! runs unmodified on NixOS, Alpine, Ubuntu, Arch, or empty containers!
//!
//! Lock-free `lock xadd` bump allocator over a lazily committed `mmap` arena makes
//! multi-threaded `par-for` (`SYS_clone` + `SYS_futex`) 100% thread-safe with zero
//! allocator lock contention!

use crate::runtime_abi::*;
use crate::x86_64::*;

/// Offsets inside the RW `.bss`/`.data` page (`PF_R | PF_W`).
pub const X86_DATA_OFF_ARGC: u32 = 0;
pub const X86_DATA_OFF_ARGV: u32 = 8;
pub const X86_DATA_OFF_HEAP_CUR: u32 = 16;
pub const X86_DATA_OFF_HEAP_LOCK: u32 = 24;

/// Relocation inside the emitted x86-64 runtime.
#[derive(Clone, Copy, Debug)]
pub struct X86RtReloc {
    pub patch_byte_off: u32,
    pub target_off: u32,
    pub kind: u8,
}

pub const X86_RT_RELOC_DATA_RIP: u8 = 0;   // `target_off` = byte offset inside RW data segment
pub const X86_RT_RELOC_RODATA_RIP: u8 = 1; // `target_off` = byte offset inside runtime rodata

/// Built-in static Linux x86-64 runtime image ready to append to `__text`.
pub struct EmittedX86Runtime {
    pub bytes: Vec<u8>,
    pub relocs: Vec<X86RtReloc>,
    pub rodata: Vec<u8>,
    pub rt_offsets: [u32; RT_COUNT],
    pub alloc_raw_off: u32,
}

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

const SHA256_H0: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

struct X86RtAsm {
    out: Vec<u8>,
    relocs: Vec<X86RtReloc>,
    rodata: Vec<u8>,
    sha_k_off: u32,
    sha_h0_off: u32,
    alloc_raw_off: u32,
    ensure_off: u32,
    cstr_copy_off: u32,
}

impl X86RtAsm {
    fn new() -> Self {
        let mut rodata = Vec::with_capacity(512);
        let sha_k_off = rodata.len() as u32;
        for &k in &SHA256_K {
            rodata.extend_from_slice(&k.to_le_bytes());
        }
        let sha_h0_off = rodata.len() as u32;
        for &h in &SHA256_H0 {
            rodata.extend_from_slice(&h.to_le_bytes());
        }
        Self {
            out: Vec::with_capacity(8192),
            relocs: Vec::with_capacity(64),
            rodata,
            sha_k_off,
            sha_h0_off,
            alloc_raw_off: 0,
            ensure_off: 0,
            cstr_copy_off: 0,
        }
    }

    fn align16(&mut self) -> u32 {
        while (self.out.len() & 15) != 0 {
            emit_nop(&mut self.out);
        }
        self.out.len() as u32
    }

    fn call_local(&mut self, target_off: u32) {
        let po = emit_call_rel32(&mut self.out, 0);
        let rel = (target_off as i64 - (po + 4) as i64) as i32;
        self.out[po..po + 4].copy_from_slice(&rel.to_le_bytes());
    }

    fn lea_data(&mut self, dst: u8, data_off: u32) {
        let po = emit_lea_rip_rel32(&mut self.out, dst, 0) as u32;
        self.relocs.push(X86RtReloc {
            patch_byte_off: po,
            target_off: data_off,
            kind: X86_RT_RELOC_DATA_RIP,
        });
    }

    fn lea_rodata(&mut self, dst: u8, ro_off: u32) {
        let po = emit_lea_rip_rel32(&mut self.out, dst, 0) as u32;
        self.relocs.push(X86RtReloc {
            patch_byte_off: po,
            target_off: ro_off,
            kind: X86_RT_RELOC_RODATA_RIP,
        });
    }

    fn emit_jcc_rel32(&mut self, cc: u8) -> usize {
        self.out.push(0x0f);
        self.out.push(cc);
        let po = self.out.len();
        self.out.extend_from_slice(&0i32.to_le_bytes());
        po
    }

    fn patch_rel32(&mut self, po: usize, target: usize) {
        let rel = (target as i64 - (po + 4) as i64) as i32;
        self.out[po..po + 4].copy_from_slice(&rel.to_le_bytes());
    }

    fn emit_add_ri32(&mut self, dst: u8, imm: i32) {
        self.out.push(0x48 | ((dst >> 3) & 1));
        if imm >= -128 && imm <= 127 {
            self.out.push(0x83);
            self.out.push(0xc0 | (dst & 7));
            self.out.push(imm as u8);
        } else {
            self.out.push(0x81);
            self.out.push(0xc0 | (dst & 7));
            self.out.extend_from_slice(&imm.to_le_bytes());
        }
    }

    fn emit_cmp_ri32(&mut self, reg: u8, imm: i32) {
        self.out.push(0x48 | ((reg >> 3) & 1));
        if imm >= -128 && imm <= 127 {
            self.out.push(0x83);
            self.out.push(0xf8 | (reg & 7));
            self.out.push(imm as u8);
        } else {
            self.out.push(0x81);
            self.out.push(0xf8 | (reg & 7));
            self.out.extend_from_slice(&imm.to_le_bytes());
        }
    }

    fn emit_and_ri32(&mut self, reg: u8, imm: i32) {
        self.out.push(0x48 | ((reg >> 3) & 1));
        if imm >= -128 && imm <= 127 {
            self.out.push(0x83);
            self.out.push(0xe0 | (reg & 7));
            self.out.push(imm as u8);
        } else {
            self.out.push(0x81);
            self.out.push(0xe0 | (reg & 7));
            self.out.extend_from_slice(&imm.to_le_bytes());
        }
    }

    /// `rep movsb`: copies `rcx` bytes from `[rsi]` to `[rdi]`.
    fn emit_rep_movsb(&mut self) {
        self.out.push(0xfc); // cld
        self.out.push(0xf3);
        self.out.push(0xa4);
    }

    /// `rep stosb`: sets `rcx` bytes at `[rdi]` to `al`.
    fn emit_rep_stosb(&mut self) {
        self.out.push(0xfc); // cld
        self.out.push(0xf3);
        self.out.push(0xaa);
    }

    /// `lock xadd [base], reg` (64-bit) -> old value returned in `reg`!
    fn emit_lock_xadd(&mut self, base: u8, reg: u8) {
        self.out.push(0xf0); // LOCK
        self.out.push(0x48 | (((reg >> 3) & 1) << 2) | ((base >> 3) & 1));
        self.out.push(0x0f);
        self.out.push(0xc1);
        self.out.push(((reg & 7) << 3) | (base & 7));
        if (base & 7) == 4 {
            self.out.push(0x24);
        }
    }

    /// `xchg [base], reg` (64-bit, implicit LOCK on x86-64!)
    fn emit_xchg_mem(&mut self, base: u8, reg: u8) {
        self.out.push(0x48 | (((reg >> 3) & 1) << 2) | ((base >> 3) & 1));
        self.out.push(0x87);
        self.out.push(((reg & 7) << 3) | (base & 7));
        if (base & 7) == 4 {
            self.out.push(0x24);
        }
    }

    /// 32-bit `ror reg, imm8`
    fn emit_ror32_imm(&mut self, reg: u8, imm: u8) {
        if reg >= 8 {
            self.out.push(0x41);
        }
        self.out.push(0xc1);
        self.out.push(0xc8 | (reg & 7));
        self.out.push(imm);
    }

    /// 32-bit `shr reg, imm8`
    fn emit_shr32_imm(&mut self, reg: u8, imm: u8) {
        if reg >= 8 {
            self.out.push(0x41);
        }
        self.out.push(0xc1);
        self.out.push(0xe8 | (reg & 7));
        self.out.push(imm);
    }

    /// 32-bit `add dst, src`
    fn emit_add32_rr(&mut self, dst: u8, src: u8) {
        if dst >= 8 || src >= 8 {
            self.out.push(0x40 | (((src >> 3) & 1) << 2) | ((dst >> 3) & 1));
        }
        self.out.push(0x01);
        self.out.push(0xc0 | ((src & 7) << 3) | (dst & 7));
    }

    /// 32-bit `xor dst, src`
    fn emit_xor32_rr(&mut self, dst: u8, src: u8) {
        if dst >= 8 || src >= 8 {
            self.out.push(0x40 | (((src >> 3) & 1) << 2) | ((dst >> 3) & 1));
        }
        self.out.push(0x31);
        self.out.push(0xc0 | ((src & 7) << 3) | (dst & 7));
    }

    /// 32-bit `and dst, src`
    fn emit_and32_rr(&mut self, dst: u8, src: u8) {
        if dst >= 8 || src >= 8 {
            self.out.push(0x40 | (((src >> 3) & 1) << 2) | ((dst >> 3) & 1));
        }
        self.out.push(0x21);
        self.out.push(0xc0 | ((src & 7) << 3) | (dst & 7));
    }

    /// 32-bit `not dst`
    fn emit_not32(&mut self, dst: u8) {
        if dst >= 8 {
            self.out.push(0x41);
        }
        self.out.push(0xf7);
        self.out.push(0xd0 | (dst & 7));
    }

    /// 32-bit `mov dst, src`
    fn emit_mov32_rr(&mut self, dst: u8, src: u8) {
        if dst == src {
            return;
        }
        if dst >= 8 || src >= 8 {
            self.out.push(0x40 | (((src >> 3) & 1) << 2) | ((dst >> 3) & 1));
        }
        self.out.push(0x89);
        self.out.push(0xc0 | ((src & 7) << 3) | (dst & 7));
    }

    /// `__rt_alloc_raw(rdi = nbytes) -> rax` (16-byte aligned, zeroed, lock-free thread-safe!)
    /// Uses a 512 MiB lazy-commit anonymous `mmap` arena for normal allocations (<= 16 MiB)
    /// and direct `mmap` for huge allocations.
    fn emit_alloc_raw(&mut self) -> u32 {
        let start = self.align16();
        // Round up to 16 bytes, min 16
        self.emit_cmp_ri32(RDI, 16);
        let j_ok = self.emit_jcc_rel32(0x83); // jae
        emit_mov_ri64(&mut self.out, RDI, 16);
        let ok_pos = self.out.len();
        self.patch_rel32(j_ok, ok_pos);
        self.emit_add_ri32(RDI, 15);
        self.emit_and_ri32(RDI, -16);

        // Large allocation (> 16 MiB) -> direct mmap
        self.emit_cmp_ri32(RDI, 16 * 1024 * 1024);
        let j_small = self.emit_jcc_rel32(0x86); // jbe
        // mmap(0, rdi, PROT_READ|PROT_WRITE=3, MAP_PRIVATE|MAP_ANON=0x22, -1, 0)
        emit_mov_rr(&mut self.out, RSI, RDI);
        emit_mov_ri64(&mut self.out, RDI, 0);
        emit_mov_ri64(&mut self.out, RDX, 3);
        emit_mov_ri64(&mut self.out, R10, 0x22);
        emit_mov_ri64(&mut self.out, R8, -1);
        emit_mov_ri64(&mut self.out, R9, 0);
        emit_mov_ri64(&mut self.out, RAX, 9); // SYS_mmap
        emit_syscall(&mut self.out);
        emit_ret(&mut self.out);

        let small_pos = self.out.len();
        self.patch_rel32(j_small, small_pos);

        // Check if arena initialized (`[HEAP_CUR] != 0`)
        self.lea_data(R8, X86_DATA_OFF_HEAP_CUR);
        emit_load_mem(&mut self.out, RAX, R8, 0);
        self.emit_cmp_ri32(RAX, 0);
        let j_fast = self.emit_jcc_rel32(0x85); // jne fast

        // Slow one-time arena init under spinlock `[HEAP_LOCK]`
        emit_push(&mut self.out, RBX);
        emit_mov_rr(&mut self.out, RBX, RDI); // save nbytes
        self.lea_data(R9, X86_DATA_OFF_HEAP_LOCK);
        let spin_lp = self.out.len();
        emit_mov_ri64(&mut self.out, RAX, 1);
        self.emit_xchg_mem(R9, RAX);
        self.emit_cmp_ri32(RAX, 0);
        let j_spin = self.emit_jcc_rel32(0x85); // jne spin_lp
        self.patch_rel32(j_spin, spin_lp);

        // Re-check `[HEAP_CUR]` under lock
        self.lea_data(R8, X86_DATA_OFF_HEAP_CUR);
        emit_load_mem(&mut self.out, RAX, R8, 0);
        self.emit_cmp_ri32(RAX, 0);
        let j_already = self.emit_jcc_rel32(0x85);

        // mmap(0, 8 GiB, PROT_RW=3, MAP_PRIV|MAP_ANON|MAP_NORESERVE=0x4022, -1, 0)
        emit_mov_ri64(&mut self.out, RDI, 0);
        emit_mov_ri64(&mut self.out, RSI, 8i64 * 1024 * 1024 * 1024); // 8 GiB lazy VA arena!
        emit_mov_ri64(&mut self.out, RDX, 3);
        emit_mov_ri64(&mut self.out, R10, 0x4022);
        emit_mov_ri64(&mut self.out, R8, -1);
        emit_mov_ri64(&mut self.out, R9, 0);
        emit_mov_ri64(&mut self.out, RAX, 9);
        emit_syscall(&mut self.out);
        self.lea_data(R8, X86_DATA_OFF_HEAP_CUR);
        emit_store_mem(&mut self.out, R8, 0, RAX);

        let already_pos = self.out.len();
        self.patch_rel32(j_already, already_pos);
        // Release spinlock
        self.lea_data(R9, X86_DATA_OFF_HEAP_LOCK);
        emit_mov_ri64(&mut self.out, RAX, 0);
        emit_store_mem(&mut self.out, R9, 0, RAX);
        emit_mov_rr(&mut self.out, RDI, RBX);
        emit_pop(&mut self.out, RBX);
        self.lea_data(R8, X86_DATA_OFF_HEAP_CUR);

        let fast_pos = self.out.len();
        self.patch_rel32(j_fast, fast_pos);
        // Lock-free bump: `rax = rdi; lock xadd [r8], rax; ret`
        emit_mov_rr(&mut self.out, RAX, RDI);
        self.emit_lock_xadd(R8, RAX);
        emit_ret(&mut self.out);
        start
    }

    /// `__rt_buf_ensure(rdi = buf, rsi = extra) -> rax = buf`
    fn emit_buf_ensure(&mut self) -> u32 {
        let start = self.align16();
        emit_load_mem(&mut self.out, R8, RDI, 8);   // len
        emit_mov_rr(&mut self.out, R9, R8);
        emit_add_rr(&mut self.out, R9, RSI);        // needed = len + extra
        emit_load_mem(&mut self.out, R10, RDI, 16); // cap
        emit_cmp_rr(&mut self.out, R9, R10);
        let j_grow = self.emit_jcc_rel32(0x87);     // ja grow
        emit_mov_rr(&mut self.out, RAX, RDI);
        emit_ret(&mut self.out);

        let grow_pos = self.out.len();
        self.patch_rel32(j_grow, grow_pos);
        emit_push(&mut self.out, RBX);
        emit_push(&mut self.out, R12);
        emit_push(&mut self.out, R13);
        emit_mov_rr(&mut self.out, RBX, RDI); // buf
        emit_mov_rr(&mut self.out, R12, R9);  // needed
        // new_cap = max(cap * 2, 64), doubled until >= needed
        emit_mov_rr(&mut self.out, R13, R10);
        emit_add_rr(&mut self.out, R13, R13);
        self.emit_cmp_ri32(R13, 64);
        let j_ge64 = self.emit_jcc_rel32(0x83);
        emit_mov_ri64(&mut self.out, R13, 64);
        let ge64_pos = self.out.len();
        self.patch_rel32(j_ge64, ge64_pos);
        let dbl_lp = self.out.len();
        emit_cmp_rr(&mut self.out, R13, R12);
        let j_cap_ok = self.emit_jcc_rel32(0x83); // jae
        emit_add_rr(&mut self.out, R13, R13);
        let j_back = emit_jmp_rel32(&mut self.out);
        self.patch_rel32(j_back, dbl_lp);
        let cap_ok_pos = self.out.len();
        self.patch_rel32(j_cap_ok, cap_ok_pos);

        // Allocate `new_cap` bytes
        emit_mov_rr(&mut self.out, RDI, R13);
        self.call_local(self.alloc_raw_off);
        // Copy old bytes: `rdi = new_ptr (rax), rsi = old_ptr, rcx = old_len`
        emit_mov_rr(&mut self.out, R12, RAX); // save new_ptr
        emit_load_mem(&mut self.out, RSI, RBX, 0);
        emit_load_mem(&mut self.out, RCX, RBX, 8);
        self.emit_cmp_ri32(RCX, 0);
        let j_nocopy = self.emit_jcc_rel32(0x84); // je
        emit_mov_rr(&mut self.out, RDI, R12);
        self.emit_rep_movsb();
        let nocopy_pos = self.out.len();
        self.patch_rel32(j_nocopy, nocopy_pos);

        emit_store_mem(&mut self.out, RBX, 0, R12);
        emit_store_mem(&mut self.out, RBX, 16, R13);
        emit_mov_rr(&mut self.out, RAX, RBX);
        emit_pop(&mut self.out, R13);
        emit_pop(&mut self.out, R12);
        emit_pop(&mut self.out, RBX);
        emit_ret(&mut self.out);
        start
    }

    /// `__rt_copy_cstr(rdi = buf, rsi = dst, rdx = max_len) -> rax = copied_len`
    fn emit_copy_cstr(&mut self) -> u32 {
        let start = self.align16();
        emit_load_mem(&mut self.out, R8, RDI, 0); // src_ptr
        emit_load_mem(&mut self.out, RCX, RDI, 8); // len
        emit_mov_rr(&mut self.out, R9, RDX);
        self.emit_add_ri32(R9, -1); // max_len - 1
        emit_cmp_rr(&mut self.out, RCX, R9);
        let j_le = self.emit_jcc_rel32(0x86); // jbe
        emit_mov_rr(&mut self.out, RCX, R9);
        let le_pos = self.out.len();
        self.patch_rel32(j_le, le_pos);
        emit_mov_rr(&mut self.out, RAX, RCX); // return len
        emit_mov_rr(&mut self.out, RDI, RSI); // dst
        emit_mov_rr(&mut self.out, RSI, R8);  // src
        self.emit_rep_movsb();
        // Null-terminate at `[rdi]` (advanced by `rep movsb`)
        emit_mov_ri64(&mut self.out, R8, 0);
        emit_store_u8_sib(&mut self.out, RDI, R8, R8);
        emit_ret(&mut self.out);
        start
    }

    /// `RT_ALLOC_CTOR(rdi = size_bytes, rsi = tag, rdx = ptr_mask) -> rax = payload_ptr`
    fn emit_alloc_ctor(&mut self) -> u32 {
        let start = self.align16();
        emit_push(&mut self.out, RBX);
        emit_push(&mut self.out, R12);
        emit_push(&mut self.out, R13);
        // Align payload size to 8, min 8
        self.emit_cmp_ri32(RDI, 8);
        let j_ge = self.emit_jcc_rel32(0x83);
        emit_mov_ri64(&mut self.out, RDI, 8);
        let ge_pos = self.out.len();
        self.patch_rel32(j_ge, ge_pos);
        self.emit_add_ri32(RDI, 7);
        self.emit_and_ri32(RDI, -8);
        emit_mov_rr(&mut self.out, RBX, RDI); // aligned size
        emit_mov_rr(&mut self.out, R12, RSI); // tag
        emit_mov_rr(&mut self.out, R13, RDX); // mask
        self.emit_add_ri32(RDI, 16);          // 16-byte header
        self.call_local(self.alloc_raw_off);
        // `[rax + 0] = 1` (rc), `[rax + 8] = tag` (matches `IR_LOAD_TAG` `[ptr - 8]`)
        emit_mov_ri64(&mut self.out, R8, 1);
        emit_store_mem(&mut self.out, RAX, 0, R8);
        emit_store_mem(&mut self.out, RAX, 8, R12);
        self.emit_add_ri32(RAX, 16);
        let _ = (RBX, R13);
        emit_pop(&mut self.out, R13);
        emit_pop(&mut self.out, R12);
        emit_pop(&mut self.out, RBX);
        emit_ret(&mut self.out);
        start
    }

    /// `RT_ALLOC_CLOSURE(rdi = fn_ptr, rsi = arity, rdx = env_words, rcx = mask) -> rax = payload_ptr`
    fn emit_alloc_closure(&mut self) -> u32 {
        let start = self.align16();
        emit_push(&mut self.out, RBX);
        emit_push(&mut self.out, R12);
        emit_push(&mut self.out, R13);
        emit_mov_rr(&mut self.out, RBX, RDI); // fn_ptr
        emit_mov_rr(&mut self.out, R12, RSI); // arity
        emit_mov_rr(&mut self.out, R13, RDX); // env_words
        // total bytes = 16 (hdr) + (2 + env_words) * 8 = 32 + env_words * 8
        emit_mov_rr(&mut self.out, RDI, RDX);
        emit_mov_ri64(&mut self.out, RCX, 3);
        emit_shl_cl(&mut self.out, RDI);
        self.emit_add_ri32(RDI, 32);
        self.call_local(self.alloc_raw_off);
        emit_mov_ri64(&mut self.out, R8, 1);
        emit_store_mem(&mut self.out, RAX, 0, R8);
        emit_store_mem(&mut self.out, RAX, 8, R8);
        self.emit_add_ri32(RAX, 16);
        // `[payload + 0] = fn_ptr`, `[payload + 8] = (env_words << 32) | arity`
        emit_store_mem(&mut self.out, RAX, 0, RBX);
        emit_mov_ri64(&mut self.out, RCX, 32);
        emit_shl_cl(&mut self.out, R13);
        emit_or_rr(&mut self.out, R13, R12);
        emit_store_mem(&mut self.out, RAX, 8, R13);
        emit_pop(&mut self.out, R13);
        emit_pop(&mut self.out, R12);
        emit_pop(&mut self.out, RBX);
        emit_ret(&mut self.out);
        start
    }

    fn emit_noop_zero(&mut self) -> u32 {
        let start = self.align16();
        emit_mov_ri64(&mut self.out, RAX, 0);
        emit_ret(&mut self.out);
        start
    }

    /// `RT_BUF_NEW(rdi = cap_bytes) -> rax = buf_ptr` (`[data, len=0, cap]`)
    fn emit_buf_new(&mut self) -> u32 {
        let start = self.align16();
        emit_push(&mut self.out, RBX);
        emit_push(&mut self.out, R12);
        emit_push(&mut self.out, R13);
        self.emit_cmp_ri32(RDI, 64);
        let j_ge = self.emit_jcc_rel32(0x83);
        emit_mov_ri64(&mut self.out, RDI, 64);
        let ge_pos = self.out.len();
        self.patch_rel32(j_ge, ge_pos);
        emit_mov_rr(&mut self.out, RBX, RDI); // cap
        emit_mov_ri64(&mut self.out, RDI, 24);
        self.call_local(self.alloc_raw_off);
        emit_mov_rr(&mut self.out, R12, RAX); // hdr
        emit_mov_rr(&mut self.out, RDI, RBX);
        self.call_local(self.alloc_raw_off);
        emit_store_mem(&mut self.out, R12, 0, RAX);
        emit_mov_ri64(&mut self.out, R8, 0);
        emit_store_mem(&mut self.out, R12, 8, R8);
        emit_store_mem(&mut self.out, R12, 16, RBX);
        emit_mov_rr(&mut self.out, RAX, R12);
        emit_pop(&mut self.out, R13);
        emit_pop(&mut self.out, R12);
        emit_pop(&mut self.out, RBX);
        emit_ret(&mut self.out);
        start
    }

    /// Generic `RT_BUF_PUSH_U{8,16,32,64,32_BE,64_BE}(rdi = buf, rsi = val) -> rax = buf`
    fn emit_buf_push_int(&mut self, width: usize, big_endian: bool) -> u32 {
        let start = self.align16();
        emit_push(&mut self.out, RBX);
        emit_push(&mut self.out, R12);
        emit_push(&mut self.out, R13);
        emit_mov_rr(&mut self.out, RBX, RDI);
        emit_mov_rr(&mut self.out, R12, RSI);
        emit_mov_ri64(&mut self.out, RSI, width as i64);
        self.call_local(self.ensure_off);
        emit_load_mem(&mut self.out, R8, RBX, 0); // data
        emit_load_mem(&mut self.out, R9, RBX, 8); // len
        if big_endian && width == 4 {
            emit_bswap32(&mut self.out, R12);
        } else if big_endian && width == 8 {
            // bswap r12 (49 0f cc)
            self.out.push(0x49);
            self.out.push(0x0f);
            self.out.push(0xc8 + (R12 & 7));
        }
        match width {
            1 => emit_store_u8_sib(&mut self.out, R8, R9, R12),
            2 => {
                // Store 2 bytes little-endian
                emit_store_u8_sib(&mut self.out, R8, R9, R12);
                emit_mov_rr(&mut self.out, RAX, R12);
                emit_mov_ri64(&mut self.out, RCX, 8);
                emit_shr_cl(&mut self.out, RAX);
                emit_mov_rr(&mut self.out, R10, R9);
                self.emit_add_ri32(R10, 1);
                emit_store_u8_sib(&mut self.out, R8, R10, RAX);
            }
            4 => emit_store_u32_sib(&mut self.out, R8, R9, R12),
            _ => emit_store_u64_sib(&mut self.out, R8, R9, R12),
        }
        self.emit_add_ri32(R9, width as i32);
        emit_store_mem(&mut self.out, RBX, 8, R9);
        emit_mov_rr(&mut self.out, RAX, RBX);
        emit_pop(&mut self.out, R13);
        emit_pop(&mut self.out, R12);
        emit_pop(&mut self.out, RBX);
        emit_ret(&mut self.out);
        start
    }

    /// `RT_BUF_PUSH_ZEROS(rdi = buf, rsi = count) -> rax = buf`
    fn emit_buf_push_zeros(&mut self) -> u32 {
        let start = self.align16();
        emit_push(&mut self.out, RBX);
        emit_push(&mut self.out, R12);
        emit_push(&mut self.out, R13);
        emit_mov_rr(&mut self.out, RBX, RDI);
        emit_mov_rr(&mut self.out, R12, RSI);
        self.call_local(self.ensure_off);
        emit_load_mem(&mut self.out, RDI, RBX, 0);
        emit_load_mem(&mut self.out, R8, RBX, 8);
        emit_add_rr(&mut self.out, RDI, R8);
        emit_mov_rr(&mut self.out, RCX, R12);
        emit_mov_ri64(&mut self.out, RAX, 0);
        self.emit_rep_stosb();
        emit_add_rr(&mut self.out, R8, R12);
        emit_store_mem(&mut self.out, RBX, 8, R8);
        emit_mov_rr(&mut self.out, RAX, RBX);
        emit_pop(&mut self.out, R13);
        emit_pop(&mut self.out, R12);
        emit_pop(&mut self.out, RBX);
        emit_ret(&mut self.out);
        start
    }

    /// `RT_BUF_PUSH_BUF(rdi = dst, rsi = src, rdx = off, rcx = len) -> rax = dst`
    fn emit_buf_compare(&mut self) -> u32 {
        let start = self.align16();
        emit_load_mem(&mut self.out, R8, RDI, 8);
        emit_load_mem(&mut self.out, R9, RSI, 8);
        emit_mov_rr(&mut self.out, RCX, R8);
        emit_cmp_rr(&mut self.out, R8, R9);
        let shorter = self.emit_jcc_rel32(0x86); // jbe
        emit_mov_rr(&mut self.out, RCX, R9);
        self.patch_rel32(shorter, self.out.len());
        // cmpsb subtracts [rdi] from [rsi]. Put the left buffer in rsi.
        emit_load_mem(&mut self.out, RAX, RDI, 0);
        emit_load_mem(&mut self.out, RDI, RSI, 0);
        emit_mov_rr(&mut self.out, RSI, RAX);
        emit_cmp_rr(&mut self.out, RCX, RCX); // ZF=1 for zero length
        self.out.extend_from_slice(&[0xfc, 0xf3, 0xa6]); // cld; repe cmpsb
        let different = self.emit_jcc_rel32(0x85);
        emit_cmp_rr(&mut self.out, R8, R9);
        self.patch_rel32(different, self.out.len());
        emit_setcc_zx(&mut self.out, RDX, CC_B);
        emit_setcc_zx(&mut self.out, RAX, CC_A);
        emit_sub_rr(&mut self.out, RAX, RDX);
        emit_ret(&mut self.out);
        start
    }

    fn emit_memmove(&mut self) -> u32 {
        let start = self.align16();
        // Preserve the destination return value and restore the SysV
        // direction flag before returning, including for overlapping copies.
        emit_mov_rr(&mut self.out, RAX, RDI);
        emit_mov_rr(&mut self.out, RCX, RDX);
        emit_cmp_rr(&mut self.out, RDI, RSI);
        let forward = self.emit_jcc_rel32(0x86); // jbe
        for reg in [RDI, RSI] {
            emit_add_rr(&mut self.out, reg, RDX);
            self.emit_add_ri32(reg, -1);
        }
        self.out.push(0xfd); // std
        self.out.extend_from_slice(&[0xf3, 0xa4]); // rep movsb backwards
        self.out.push(0xfc); // cld
        emit_ret(&mut self.out);
        self.patch_rel32(forward, self.out.len());
        self.emit_rep_movsb();
        emit_ret(&mut self.out);
        start
    }

    fn emit_buf_push_buf(&mut self) -> u32 {
        let start = self.align16();
        emit_push(&mut self.out, RBX);
        emit_push(&mut self.out, R12);
        emit_push(&mut self.out, R13);
        emit_push(&mut self.out, R14);
        emit_push(&mut self.out, R15);
        emit_mov_rr(&mut self.out, RBX, RDI); // dst
        emit_mov_rr(&mut self.out, R12, RSI); // src
        emit_mov_rr(&mut self.out, R13, RDX); // off
        emit_mov_rr(&mut self.out, R14, RCX); // len
        emit_mov_rr(&mut self.out, RSI, RCX);
        self.call_local(self.ensure_off);
        emit_load_mem(&mut self.out, RDI, RBX, 0);
        emit_load_mem(&mut self.out, R15, RBX, 8);
        emit_add_rr(&mut self.out, RDI, R15);
        emit_load_mem(&mut self.out, RSI, R12, 0);
        emit_add_rr(&mut self.out, RSI, R13);
        emit_mov_rr(&mut self.out, RCX, R14);
        self.emit_rep_movsb();
        emit_add_rr(&mut self.out, R15, R14);
        emit_store_mem(&mut self.out, RBX, 8, R15);
        emit_mov_rr(&mut self.out, RAX, RBX);
        emit_pop(&mut self.out, R15);
        emit_pop(&mut self.out, R14);
        emit_pop(&mut self.out, R13);
        emit_pop(&mut self.out, R12);
        emit_pop(&mut self.out, RBX);
        emit_ret(&mut self.out);
        start
    }

    /// `RT_BUF_SET_LEN(rdi = buf, rsi = new_len) -> rax = buf`
    fn emit_buf_set_len(&mut self) -> u32 {
        let start = self.align16();
        emit_store_mem(&mut self.out, RDI, 8, RSI);
        emit_mov_rr(&mut self.out, RAX, RDI);
        emit_ret(&mut self.out);
        start
    }

    /// `RT_BUF_RESIZE_ZERO(rdi = buf, rsi = new_len) -> rax = buf`
    fn emit_buf_resize_zero(&mut self) -> u32 {
        let start = self.align16();
        emit_push(&mut self.out, RBX);
        emit_push(&mut self.out, R12);
        emit_push(&mut self.out, R13);
        emit_mov_rr(&mut self.out, RBX, RDI);
        emit_mov_rr(&mut self.out, R12, RSI);
        emit_mov_ri64(&mut self.out, R8, 0);
        emit_store_mem(&mut self.out, RBX, 8, R8); // len = 0
        self.call_local(self.ensure_off);
        emit_load_mem(&mut self.out, RDI, RBX, 0);
        emit_mov_rr(&mut self.out, RCX, R12);
        emit_mov_ri64(&mut self.out, RAX, 0);
        self.emit_rep_stosb();
        emit_store_mem(&mut self.out, RBX, 8, R12);
        emit_mov_rr(&mut self.out, RAX, RBX);
        emit_pop(&mut self.out, R13);
        emit_pop(&mut self.out, R12);
        emit_pop(&mut self.out, RBX);
        emit_ret(&mut self.out);
        start
    }

    /// `RT_BUF_EQ(rdi = a, rsi = b) -> rax = 0/1`
    fn emit_buf_eq(&mut self) -> u32 {
        let start = self.align16();
        emit_load_mem(&mut self.out, RCX, RDI, 8);
        emit_load_mem(&mut self.out, R8, RSI, 8);
        emit_cmp_rr(&mut self.out, RCX, R8);
        let j_ne = self.emit_jcc_rel32(0x85);
        emit_load_mem(&mut self.out, R8, RDI, 0);
        emit_load_mem(&mut self.out, R9, RSI, 0);
        emit_mov_ri64(&mut self.out, R10, 0);
        let lp = self.out.len();
        emit_cmp_rr(&mut self.out, R10, RCX);
        let j_eq = self.emit_jcc_rel32(0x83); // jae -> true
        emit_load_u8_sib(&mut self.out, RAX, R8, R10);
        emit_load_u8_sib(&mut self.out, R11, R9, R10);
        emit_cmp_rr(&mut self.out, RAX, R11);
        let j_diff = self.emit_jcc_rel32(0x85);
        self.emit_add_ri32(R10, 1);
        let jb = emit_jmp_rel32(&mut self.out);
        self.patch_rel32(jb, lp);
        let eq_pos = self.out.len();
        self.patch_rel32(j_eq, eq_pos);
        emit_mov_ri64(&mut self.out, RAX, 1);
        emit_ret(&mut self.out);
        let ne_pos = self.out.len();
        self.patch_rel32(j_ne, ne_pos);
        self.patch_rel32(j_diff, ne_pos);
        emit_mov_ri64(&mut self.out, RAX, 0);
        emit_ret(&mut self.out);
        start
    }

    /// `RT_BUF_SLICE_EQ(rdi = a, rsi = off, rdx = len, rcx = b) -> rax = 0/1`
    fn emit_buf_slice_eq(&mut self) -> u32 {
        let start = self.align16();
        emit_load_mem(&mut self.out, R8, RCX, 8);
        emit_cmp_rr(&mut self.out, RDX, R8);
        let j_ne = self.emit_jcc_rel32(0x85);
        emit_load_mem(&mut self.out, R8, RDI, 0);
        emit_add_rr(&mut self.out, R8, RSI);
        emit_load_mem(&mut self.out, R9, RCX, 0);
        emit_mov_ri64(&mut self.out, R10, 0);
        let lp = self.out.len();
        emit_cmp_rr(&mut self.out, R10, RDX);
        let j_eq = self.emit_jcc_rel32(0x83);
        emit_load_u8_sib(&mut self.out, RAX, R8, R10);
        emit_load_u8_sib(&mut self.out, R11, R9, R10);
        emit_cmp_rr(&mut self.out, RAX, R11);
        let j_diff = self.emit_jcc_rel32(0x85);
        self.emit_add_ri32(R10, 1);
        let jb = emit_jmp_rel32(&mut self.out);
        self.patch_rel32(jb, lp);
        let eq_pos = self.out.len();
        self.patch_rel32(j_eq, eq_pos);
        emit_mov_ri64(&mut self.out, RAX, 1);
        emit_ret(&mut self.out);
        let ne_pos = self.out.len();
        self.patch_rel32(j_ne, ne_pos);
        self.patch_rel32(j_diff, ne_pos);
        emit_mov_ri64(&mut self.out, RAX, 0);
        emit_ret(&mut self.out);
        start
    }

    /// `RT_BUF_FNV1A(rdi = buf, rsi = off, rdx = len) -> rax = hash`
    fn emit_buf_fnv1a(&mut self) -> u32 {
        let start = self.align16();
        emit_load_mem(&mut self.out, R8, RDI, 0);
        emit_add_rr(&mut self.out, R8, RSI);
        emit_mov_ri64(&mut self.out, RAX, 0xcbf29ce484222325u64 as i64);
        emit_mov_ri64(&mut self.out, R9, 0x00000100000001b3u64 as i64);
        emit_mov_ri64(&mut self.out, R10, 0);
        let lp = self.out.len();
        emit_cmp_rr(&mut self.out, R10, RDX);
        let j_done = self.emit_jcc_rel32(0x83);
        emit_load_u8_sib(&mut self.out, R11, R8, R10);
        emit_xor_rr(&mut self.out, RAX, R11);
        emit_imul_rr(&mut self.out, RAX, R9);
        self.emit_add_ri32(R10, 1);
        let jb = emit_jmp_rel32(&mut self.out);
        self.patch_rel32(jb, lp);
        let done_pos = self.out.len();
        self.patch_rel32(j_done, done_pos);
        emit_ret(&mut self.out);
        start
    }

    fn byte_view(&mut self) {
        emit_mov_ri64(&mut self.out, RDI, 24);
        self.call_local(self.alloc_raw_off);
        emit_store_mem(&mut self.out, RAX, 0, RBX);
        emit_store_mem(&mut self.out, RAX, 8, R12);
        emit_mov_ri64(&mut self.out, R10, 0);
        emit_store_mem(&mut self.out, RAX, 16, R10);
    }

    fn emit_str_to_buf(&mut self) -> u32 {
        let start = self.align16();
        for r in [RBX, R12, R13] { emit_push(&mut self.out, r); }
        emit_load_mem(&mut self.out, R12, RDI, 0);
        emit_mov_rr(&mut self.out, RBX, RDI);
        self.emit_add_ri32(RBX, 8);
        self.byte_view();
        for r in [R13, R12, RBX] { emit_pop(&mut self.out, r); }
        emit_ret(&mut self.out);
        start
    }

    fn emit_map_package(&mut self) -> u32 {
        let start = self.align16();
        for r in [RBX, R12, R13] { emit_push(&mut self.out, r); }
        emit_mov_rr(&mut self.out, R12, RSI);
        emit_mov_rr(&mut self.out, R8, RDI);
        emit_mov_ri64(&mut self.out, RDI, 0);
        emit_mov_ri64(&mut self.out, RDX, 1); // PROT_READ
        emit_mov_ri64(&mut self.out, R10, 2); // MAP_PRIVATE
        emit_mov_ri64(&mut self.out, R9, 0);
        emit_mov_ri64(&mut self.out, RAX, 9); // SYS_mmap
        emit_syscall(&mut self.out);
        self.emit_cmp_ri32(RAX, 0);
        let failed = self.emit_jcc_rel32(0x8c); // Linux already returned -errno
        emit_mov_rr(&mut self.out, RBX, RAX);
        self.byte_view();
        self.patch_rel32(failed, self.out.len());
        for r in [R13, R12, RBX] { emit_pop(&mut self.out, r); }
        emit_ret(&mut self.out);
        start
    }

    /// `RT_BUF_PUSH_STR(rdi = dst_buf, rsi = rodata_str) -> rax = dst_buf`
    fn emit_buf_push_str(&mut self) -> u32 {
        let start = self.align16();
        emit_push(&mut self.out, RBX);
        emit_push(&mut self.out, R12);
        emit_push(&mut self.out, R13);
        emit_mov_rr(&mut self.out, RBX, RDI);
        emit_mov_rr(&mut self.out, R12, RSI);
        emit_load_mem(&mut self.out, R13, R12, 0); // slen
        emit_mov_rr(&mut self.out, RSI, R13);
        self.call_local(self.ensure_off);
        emit_load_mem(&mut self.out, RDI, RBX, 0);
        emit_load_mem(&mut self.out, R8, RBX, 8);
        emit_add_rr(&mut self.out, RDI, R8);
        emit_mov_rr(&mut self.out, RSI, R12);
        self.emit_add_ri32(RSI, 8);
        emit_mov_rr(&mut self.out, RCX, R13);
        self.emit_rep_movsb();
        emit_add_rr(&mut self.out, R8, R13);
        emit_store_mem(&mut self.out, RBX, 8, R8);
        emit_mov_rr(&mut self.out, RAX, RBX);
        emit_pop(&mut self.out, R13);
        emit_pop(&mut self.out, R12);
        emit_pop(&mut self.out, RBX);
        emit_ret(&mut self.out);
        start
    }

    /// `RT_CLI_ARGC() -> rax`
    fn emit_cli_argc(&mut self) -> u32 {
        let start = self.align16();
        self.lea_data(R8, X86_DATA_OFF_ARGC);
        emit_load_mem(&mut self.out, RAX, R8, 0);
        emit_ret(&mut self.out);
        start
    }

    /// `RT_CLI_ARGV(rdi = idx) -> rax = buf`
    fn emit_cli_argv(&mut self) -> u32 {
        let start = self.align16();
        emit_push(&mut self.out, RBX);
        emit_push(&mut self.out, R12);
        emit_push(&mut self.out, R13);
        self.lea_data(R8, X86_DATA_OFF_ARGC);
        emit_load_mem(&mut self.out, R9, R8, 0);
        emit_cmp_rr(&mut self.out, RDI, R9);
        let j_oob = self.emit_jcc_rel32(0x83); // jae oob
        self.lea_data(R8, X86_DATA_OFF_ARGV);
        emit_load_mem(&mut self.out, R8, R8, 0);
        emit_mov_rr(&mut self.out, R9, RDI);
        emit_mov_ri64(&mut self.out, RCX, 3);
        emit_shl_cl(&mut self.out, R9);
        emit_load_u64_sib(&mut self.out, RBX, R8, R9); // cstr = argv[idx]
        // strlen(rbx) -> r12
        emit_mov_ri64(&mut self.out, R12, 0);
        let slp = self.out.len();
        emit_load_u8_sib(&mut self.out, RAX, RBX, R12);
        self.emit_cmp_ri32(RAX, 0);
        let j_sdone = self.emit_jcc_rel32(0x84);
        self.emit_add_ri32(R12, 1);
        let sjb = emit_jmp_rel32(&mut self.out);
        self.patch_rel32(sjb, slp);
        let sdone_pos = self.out.len();
        self.patch_rel32(j_sdone, sdone_pos);
        // Alloc ByteBuf header pointing directly to cstr (cap=0)
        emit_mov_ri64(&mut self.out, RDI, 24);
        self.call_local(self.alloc_raw_off);
        emit_store_mem(&mut self.out, RAX, 0, RBX);
        emit_store_mem(&mut self.out, RAX, 8, R12);
        emit_mov_ri64(&mut self.out, R8, 0);
        emit_store_mem(&mut self.out, RAX, 16, R8);
        emit_pop(&mut self.out, R13);
        emit_pop(&mut self.out, R12);
        emit_pop(&mut self.out, RBX);
        emit_ret(&mut self.out);

        let oob_pos = self.out.len();
        self.patch_rel32(j_oob, oob_pos);
        emit_mov_ri64(&mut self.out, RDI, 24);
        self.call_local(self.alloc_raw_off);
        emit_pop(&mut self.out, R13);
        emit_pop(&mut self.out, R12);
        emit_pop(&mut self.out, RBX);
        emit_ret(&mut self.out);
        start
    }

    // RBX = fd, R12 = limit, R13 = output. Store the number actually read.
    fn read_buffer(&mut self, scratch: i32) {
        // Alloc ByteBuf header (24B) + data (max(limit + 1, 64))
        emit_mov_ri64(&mut self.out, RDI, 24);
        self.call_local(self.alloc_raw_off);
        emit_mov_rr(&mut self.out, R13, RAX); // buf_hdr
        emit_mov_rr(&mut self.out, RDI, R12);
        self.emit_add_ri32(RDI, 64);
        emit_mov_rr(&mut self.out, R14, RDI); // cap
        self.call_local(self.alloc_raw_off);
        emit_store_mem(&mut self.out, R13, 0, RAX);
        emit_store_mem(&mut self.out, R13, 8, R12);
        emit_store_mem(&mut self.out, R13, 16, R14);

        // Read loop: read(fd, data + off, limit - off)
        emit_mov_rr(&mut self.out, R14, RAX); // data_ptr
        emit_mov_ri64(&mut self.out, RAX, 0); // off -> store in [rsp + scratch]
        emit_store_mem(&mut self.out, RSP, scratch, RAX);
        let rlp = self.out.len();
        emit_load_mem(&mut self.out, R8, RSP, scratch);
        emit_cmp_rr(&mut self.out, R8, R12);
        let j_rdone = self.emit_jcc_rel32(0x83); // jae
        emit_mov_rr(&mut self.out, RDI, RBX);
        emit_mov_rr(&mut self.out, RSI, R14);
        emit_add_rr(&mut self.out, RSI, R8);
        emit_mov_rr(&mut self.out, RDX, R12);
        emit_sub_rr(&mut self.out, RDX, R8);
        emit_mov_ri64(&mut self.out, RAX, 0); // SYS_read
        emit_syscall(&mut self.out);
        self.emit_cmp_ri32(RAX, 0);
        let j_rdone2 = self.emit_jcc_rel32(0x8e); // jle
        emit_load_mem(&mut self.out, R8, RSP, scratch);
        emit_add_rr(&mut self.out, R8, RAX);
        emit_store_mem(&mut self.out, RSP, scratch, R8);
        let rjb = emit_jmp_rel32(&mut self.out);
        self.patch_rel32(rjb, rlp);

        let rdone_pos = self.out.len();
        self.patch_rel32(j_rdone, rdone_pos);
        self.patch_rel32(j_rdone2, rdone_pos);
        emit_load_mem(&mut self.out, R8, RSP, scratch);
        emit_store_mem(&mut self.out, R13, 8, R8);
    }

    fn emit_io_read(&mut self) -> u32 {
        let start = self.align16();
        for r in [RBX, R12, R13, R14] { emit_push(&mut self.out, r); }
        emit_sub_rsp_imm32(&mut self.out, 8);
        emit_mov_rr(&mut self.out, R12, RDI);
        emit_mov_ri64(&mut self.out, RBX, 0);
        self.read_buffer(0);
        emit_mov_rr(&mut self.out, RAX, R13);
        emit_add_rsp_imm32(&mut self.out, 8);
        for r in [R14, R13, R12, RBX] { emit_pop(&mut self.out, r); }
        emit_ret(&mut self.out);
        start
    }

    /// `RT_FS_READ_FILE(rdi = path_buf) -> rax = buf (0 on error)`
    fn emit_fs_read_file(&mut self) -> u32 {
        let start = self.align16();
        emit_push(&mut self.out, RBP);
        emit_mov_rr(&mut self.out, RBP, RSP);
        emit_push(&mut self.out, RBX);
        emit_push(&mut self.out, R12);
        emit_push(&mut self.out, R13);
        emit_push(&mut self.out, R14);
        // 4096B path buf + 160B struct stat = 4256B -> 4272B (16B aligned)
        emit_sub_rsp_imm32(&mut self.out, 4272);

        // Copy NUL-terminated path to `[rsp]`
        emit_mov_rr(&mut self.out, RSI, RSP);
        emit_mov_ri64(&mut self.out, RDX, 4096);
        self.call_local(self.cstr_copy_off);

        // openat(AT_FDCWD=-100, path=rsp, O_RDONLY=0, 0)
        emit_mov_ri64(&mut self.out, RDI, -100);
        emit_mov_rr(&mut self.out, RSI, RSP);
        emit_mov_ri64(&mut self.out, RDX, 0);
        emit_mov_ri64(&mut self.out, R10, 0);
        emit_mov_ri64(&mut self.out, RAX, 257); // SYS_openat
        emit_syscall(&mut self.out);
        self.emit_cmp_ri32(RAX, 0);
        let j_err1 = self.emit_jcc_rel32(0x8c); // jl err
        emit_mov_rr(&mut self.out, RBX, RAX);   // fd

        // fstat(fd, rsp + 4096)
        emit_mov_rr(&mut self.out, RDI, RBX);
        emit_mov_rr(&mut self.out, RSI, RSP);
        self.emit_add_ri32(RSI, 4096);
        emit_mov_ri64(&mut self.out, RAX, 5); // SYS_fstat
        emit_syscall(&mut self.out);
        self.emit_cmp_ri32(RAX, 0);
        let j_err2 = self.emit_jcc_rel32(0x8c);
        // Linux x86_64 `struct stat.st_size` is at offset +48!
        emit_mov_rr(&mut self.out, RSI, RSP);
        self.emit_add_ri32(RSI, 4096 + 48);
        emit_load_mem(&mut self.out, R12, RSI, 0); // file_size

        self.read_buffer(4256);
        // close(fd)
        emit_mov_rr(&mut self.out, RDI, RBX);
        emit_mov_ri64(&mut self.out, RAX, 3); // SYS_close
        emit_syscall(&mut self.out);
        emit_mov_rr(&mut self.out, RAX, R13);
        let j_ret = emit_jmp_rel32(&mut self.out);

        let err2_pos = self.out.len();
        self.patch_rel32(j_err2, err2_pos);
        emit_mov_rr(&mut self.out, RDI, RBX);
        emit_mov_ri64(&mut self.out, RAX, 3);
        emit_syscall(&mut self.out);
        let err1_pos = self.out.len();
        self.patch_rel32(j_err1, err1_pos);
        emit_mov_ri64(&mut self.out, RAX, 0);

        let ret_pos = self.out.len();
        self.patch_rel32(j_ret, ret_pos);
        emit_add_rsp_imm32(&mut self.out, 4272);
        emit_pop(&mut self.out, R14);
        emit_pop(&mut self.out, R13);
        emit_pop(&mut self.out, R12);
        emit_pop(&mut self.out, RBX);
        emit_pop(&mut self.out, RBP);
        emit_ret(&mut self.out);
        start
    }

    /// `RT_FS_WRITE_FILE` / `RT_FS_WRITE_EXEC(rdi = path_buf, rsi = data_buf) -> rax (0=ok, -1=err)`
    fn emit_fs_write(&mut self, mode: i64) -> u32 {
        let start = self.align16();
        emit_push(&mut self.out, RBP);
        emit_mov_rr(&mut self.out, RBP, RSP);
        emit_push(&mut self.out, RBX);
        emit_push(&mut self.out, R12);
        emit_push(&mut self.out, R13);
        emit_push(&mut self.out, R14);
        emit_sub_rsp_imm32(&mut self.out, 4112);

        emit_mov_rr(&mut self.out, R12, RSI); // data_buf
        emit_mov_rr(&mut self.out, RSI, RSP);
        emit_mov_ri64(&mut self.out, RDX, 4096);
        self.call_local(self.cstr_copy_off);

        // unlink old file first (fresh inode for executables!)
        emit_mov_rr(&mut self.out, RDI, RSP);
        emit_mov_ri64(&mut self.out, RAX, 87); // SYS_unlink
        emit_syscall(&mut self.out);

        // openat(AT_FDCWD=-100, path=rsp, O_WRONLY|O_CREAT|O_TRUNC=0x241, mode)
        emit_mov_ri64(&mut self.out, RDI, -100);
        emit_mov_rr(&mut self.out, RSI, RSP);
        emit_mov_ri64(&mut self.out, RDX, 0x241);
        emit_mov_ri64(&mut self.out, R10, mode);
        emit_mov_ri64(&mut self.out, RAX, 257); // SYS_openat
        emit_syscall(&mut self.out);
        self.emit_cmp_ri32(RAX, 0);
        let j_err = self.emit_jcc_rel32(0x8c);
        emit_mov_rr(&mut self.out, RBX, RAX); // fd

        let j_werr = self.write_all(4096);
        emit_mov_rr(&mut self.out, RDI, RBX);
        emit_mov_ri64(&mut self.out, RAX, 3); // SYS_close
        emit_syscall(&mut self.out);
        if mode == 0o755 {
            emit_mov_rr(&mut self.out, RDI, RSP);
            emit_mov_ri64(&mut self.out, RSI, 0o755);
            emit_mov_ri64(&mut self.out, RAX, 90); // SYS_chmod
            emit_syscall(&mut self.out);
        }
        emit_mov_ri64(&mut self.out, RAX, 0);
        let j_ret = emit_jmp_rel32(&mut self.out);

        let werr_pos = self.out.len();
        self.patch_rel32(j_werr, werr_pos);
        emit_mov_rr(&mut self.out, RDI, RBX);
        emit_mov_ri64(&mut self.out, RAX, 3);
        emit_syscall(&mut self.out);
        let err_pos = self.out.len();
        self.patch_rel32(j_err, err_pos);
        emit_mov_ri64(&mut self.out, RAX, -1);

        let ret_pos = self.out.len();
        self.patch_rel32(j_ret, ret_pos);
        emit_add_rsp_imm32(&mut self.out, 4112);
        emit_pop(&mut self.out, R14);
        emit_pop(&mut self.out, R13);
        emit_pop(&mut self.out, R12);
        emit_pop(&mut self.out, RBX);
        emit_pop(&mut self.out, RBP);
        emit_ret(&mut self.out);
        start
    }

    // R12 holds the buffer and RBX the descriptor. Return the failure jump.
    fn write_all(&mut self, sent_slot: i32) -> usize {
        emit_load_mem(&mut self.out, R13, R12, 0); // ptr
        emit_load_mem(&mut self.out, R14, R12, 8); // total_len
        emit_mov_ri64(&mut self.out, R8, 0);
        emit_store_mem(&mut self.out, RSP, sent_slot, R8);
        let wlp = self.out.len();
        emit_load_mem(&mut self.out, R8, RSP, sent_slot);
        emit_cmp_rr(&mut self.out, R8, R14);
        let j_wdone = self.emit_jcc_rel32(0x83);
        emit_mov_rr(&mut self.out, RDI, RBX);
        emit_mov_rr(&mut self.out, RSI, R13);
        emit_add_rr(&mut self.out, RSI, R8);
        emit_mov_rr(&mut self.out, RDX, R14);
        emit_sub_rr(&mut self.out, RDX, R8);
        emit_mov_ri64(&mut self.out, RAX, 1); // SYS_write
        emit_syscall(&mut self.out);
        self.emit_cmp_ri32(RAX, 0);
        let j_werr = self.emit_jcc_rel32(0x8e);
        emit_load_mem(&mut self.out, R8, RSP, sent_slot);
        emit_add_rr(&mut self.out, R8, RAX);
        emit_store_mem(&mut self.out, RSP, sent_slot, R8);
        let wjb = emit_jmp_rel32(&mut self.out);
        self.patch_rel32(wjb, wlp);

        let wdone_pos = self.out.len();
        self.patch_rel32(j_wdone, wdone_pos);
        j_werr
    }

    fn emit_io_write(&mut self) -> u32 {
        let start = self.align16();
        for r in [RBX, R12, R13, R14] {
            emit_push(&mut self.out, r);
        }
        emit_sub_rsp_imm32(&mut self.out, 8);
        emit_mov_rr(&mut self.out, R12, RDI);
        emit_mov_ri64(&mut self.out, RBX, 1);
        let failed = self.write_all(0);
        emit_add_rsp_imm32(&mut self.out, 8);
        for r in [R14, R13, R12, RBX] {
            emit_pop(&mut self.out, r);
        }
        emit_mov_ri64(&mut self.out, RAX, 0);
        emit_ret(&mut self.out);
        self.patch_rel32(failed, self.out.len());
        self.out.extend_from_slice(&[0x0f, 0x0b]); // ud2
        start
    }

    /// `RT_IO_PRINT_BUF` (fd=1) / `RT_IO_EPRINT_BUF` (fd=2)
    fn emit_io_print_buf(&mut self, fd: i64) -> u32 {
        let start = self.align16();
        emit_load_mem(&mut self.out, RSI, RDI, 0);
        emit_load_mem(&mut self.out, RDX, RDI, 8);
        emit_mov_ri64(&mut self.out, RDI, fd);
        emit_mov_ri64(&mut self.out, RAX, 1); // SYS_write
        emit_syscall(&mut self.out);
        emit_ret(&mut self.out);
        start
    }

    /// `RT_IO_PRINT_INT(rdi = val) -> rax` (decimal + `\n` to stdout)
    fn emit_io_print_int(&mut self) -> u32 {
        let start = self.align16();
        emit_push(&mut self.out, RBP);
        emit_mov_rr(&mut self.out, RBP, RSP);
        emit_sub_rsp_imm32(&mut self.out, 48);
        // Buffer at `[rsp..rsp+32]`, build digits backwards from `rsp + 31`
        emit_mov_ri64(&mut self.out, R9, 31);
        emit_mov_ri64(&mut self.out, R8, 10); // '\n'
        emit_store_u8_sib(&mut self.out, RSP, R9, R8);
        emit_mov_ri64(&mut self.out, R10, 0); // is_neg
        emit_mov_rr(&mut self.out, RAX, RDI);
        self.emit_cmp_ri32(RAX, 0);
        let j_pos = self.emit_jcc_rel32(0x8d); // jge
        emit_mov_ri64(&mut self.out, R10, 1);
        emit_neg_r(&mut self.out, RAX);
        let pos_p = self.out.len();
        self.patch_rel32(j_pos, pos_p);
        emit_mov_ri64(&mut self.out, R11, 10);
        let dlp = self.out.len();
        self.emit_add_ri32(R9, -1);
        emit_mov_ri64(&mut self.out, RDX, 0);
        // div r11 (49 f7 f3)
        self.out.push(0x49);
        self.out.push(0xf7);
        self.out.push(0xf3);
        self.emit_add_ri32(RDX, 48);
        emit_store_u8_sib(&mut self.out, RSP, R9, RDX);
        self.emit_cmp_ri32(RAX, 0);
        let j_more = self.emit_jcc_rel32(0x85);
        self.patch_rel32(j_more, dlp);
        self.emit_cmp_ri32(R10, 0);
        let j_noneg = self.emit_jcc_rel32(0x84);
        self.emit_add_ri32(R9, -1);
        emit_mov_ri64(&mut self.out, R8, 45); // '-'
        emit_store_u8_sib(&mut self.out, RSP, R9, R8);
        let noneg_p = self.out.len();
        self.patch_rel32(j_noneg, noneg_p);

        // write(1, rsp + r9, 32 - r9)
        emit_mov_rr(&mut self.out, RSI, RSP);
        emit_add_rr(&mut self.out, RSI, R9);
        emit_mov_ri64(&mut self.out, RDX, 32);
        emit_sub_rr(&mut self.out, RDX, R9);
        emit_mov_ri64(&mut self.out, RDI, 1);
        emit_mov_ri64(&mut self.out, RAX, 1); // SYS_write
        emit_syscall(&mut self.out);
        emit_add_rsp_imm32(&mut self.out, 48);
        emit_pop(&mut self.out, RBP);
        emit_ret(&mut self.out);
        start
    }

    /// `RT_TIME_NOW_NS() -> rax = monotonic nanoseconds`
    fn emit_time_now_ns(&mut self) -> u32 {
        let start = self.align16();
        emit_sub_rsp_imm32(&mut self.out, 24);
        emit_mov_ri64(&mut self.out, RDI, 1); // CLOCK_MONOTONIC
        emit_mov_rr(&mut self.out, RSI, RSP);
        emit_mov_ri64(&mut self.out, RAX, 228); // SYS_clock_gettime
        emit_syscall(&mut self.out);
        emit_load_mem(&mut self.out, RAX, RSP, 0); // tv_sec
        emit_mov_ri64(&mut self.out, R8, 1_000_000_000);
        emit_imul_rr(&mut self.out, RAX, R8);
        emit_load_mem(&mut self.out, R9, RSP, 8); // tv_nsec
        emit_add_rr(&mut self.out, RAX, R9);
        emit_add_rsp_imm32(&mut self.out, 24);
        emit_ret(&mut self.out);
        start
    }

    /// `RT_SYS_EXIT(rdi = code) -> noreturn`
    fn emit_sys_exit(&mut self) -> u32 {
        let start = self.align16();
        emit_mov_ri64(&mut self.out, RAX, 231); // SYS_exit_group
        emit_syscall(&mut self.out);
        emit_ret(&mut self.out);
        start
    }

    /// `RT_SHA256_PAGE(rdi = src_buf, rsi = off, rdx = len, rcx = dst_buf, r8 = dst_off) -> rax = 0`
    /// Full FIPS 180-4 SHA-256 over arbitrary byte slice (multi-block, exact standard padding!).
    fn emit_sha256_page(&mut self) -> u32 {
        let start = self.align16();
        emit_push(&mut self.out, RBP);
        emit_mov_rr(&mut self.out, RBP, RSP);
        emit_push(&mut self.out, RBX);
        emit_push(&mut self.out, R12);
        emit_push(&mut self.out, R13);
        emit_push(&mut self.out, R14);
        emit_push(&mut self.out, R15);
        // Stack layout (all relative to RSP, 512 bytes):
        //   [rsp +   0..256]: W[0..64] (u32)
        //   [rsp + 256..288]: H[0..8]  (u32)
        //   [rsp + 288..320]: a..h     (u32)
        //   [rsp + 320..448]: final pad block(s) (128 bytes)
        //   [rsp + 448]: src_ptr
        //   [rsp + 456]: total_len
        //   [rsp + 464]: dst_ptr
        //   [rsp + 472]: cur_off
        //   [rsp + 480]: n_pad_blocks (1 or 2)
        //   [rsp + 488]: pad_idx
        emit_sub_rsp_imm32(&mut self.out, 512);

        emit_load_mem(&mut self.out, R9, RDI, 0);
        emit_add_rr(&mut self.out, R9, RSI); // src_ptr
        emit_store_mem(&mut self.out, RSP, 448, R9);
        emit_store_mem(&mut self.out, RSP, 456, RDX);
        emit_load_mem(&mut self.out, R10, RCX, 0);
        emit_add_rr(&mut self.out, R10, R8); // dst_ptr
        emit_store_mem(&mut self.out, RSP, 464, R10);

        // Initialize H[0..8] from SHA256_H0 in rodata
        self.lea_rodata(RSI, self.sha_h0_off);
        emit_mov_rr(&mut self.out, RDI, RSP);
        self.emit_add_ri32(RDI, 256);
        emit_mov_ri64(&mut self.out, RCX, 32);
        self.emit_rep_movsb();

        // Prepare padded tail in `[rsp + 320..448]`:
        // Zero 128 bytes first
        emit_mov_rr(&mut self.out, RDI, RSP);
        self.emit_add_ri32(RDI, 320);
        emit_mov_ri64(&mut self.out, RCX, 128);
        emit_mov_ri64(&mut self.out, RAX, 0);
        self.emit_rep_stosb();

        // rem = total_len & 63, full_bytes = total_len & !63
        emit_load_mem(&mut self.out, R12, RSP, 456); // total_len
        emit_mov_rr(&mut self.out, R13, R12);
        self.emit_and_ri32(R13, 63); // rem
        emit_mov_rr(&mut self.out, R14, R12);
        emit_sub_rr(&mut self.out, R14, R13); // full_bytes

        // Copy `rem` trailing bytes into `[rsp + 320]`
        emit_load_mem(&mut self.out, RSI, RSP, 448);
        emit_add_rr(&mut self.out, RSI, R14);
        emit_mov_rr(&mut self.out, RDI, RSP);
        self.emit_add_ri32(RDI, 320);
        emit_mov_rr(&mut self.out, RCX, R13);
        self.emit_rep_movsb();
        // Append 0x80 at `[rsp + 320 + rem]`
        emit_mov_rr(&mut self.out, R8, RSP);
        self.emit_add_ri32(R8, 320);
        emit_mov_ri64(&mut self.out, R9, 0x80);
        emit_store_u8_sib(&mut self.out, R8, R13, R9);
        // Bit length (u64 big-endian) at offset 56 (if rem < 56 -> 1 pad block) or 120 (2 pad blocks)
        emit_mov_rr(&mut self.out, RAX, R12);
        emit_mov_ri64(&mut self.out, RCX, 3);
        emit_shl_cl(&mut self.out, RAX); // total_bits
        // bswap64 rax (48 0f c8)
        self.out.push(0x48);
        self.out.push(0x0f);
        self.out.push(0xc8);
        self.emit_cmp_ri32(R13, 56);
        let j_two = self.emit_jcc_rel32(0x83); // jae -> 2 blocks
        emit_store_mem(&mut self.out, RSP, 320 + 56, RAX);
        emit_mov_ri64(&mut self.out, R9, 64); // pad_bytes = 64
        let j_pad_set = emit_jmp_rel32(&mut self.out);
        let two_p = self.out.len();
        self.patch_rel32(j_two, two_p);
        emit_store_mem(&mut self.out, RSP, 320 + 120, RAX);
        emit_mov_ri64(&mut self.out, R9, 128); // pad_bytes = 128
        let pad_set_p = self.out.len();
        self.patch_rel32(j_pad_set, pad_set_p);
        emit_store_mem(&mut self.out, RSP, 480, R9); // pad_bytes
        emit_mov_ri64(&mut self.out, R8, 0);
        emit_store_mem(&mut self.out, RSP, 472, R8); // cur_off = 0
        emit_store_mem(&mut self.out, RSP, 488, R8); // pad_off = 0

        // Block loop: first process `cur_off < full_bytes` from `src_ptr`, then `pad_off < pad_bytes` from `rsp + 320`!
        let blk_lp = self.out.len();
        emit_load_mem(&mut self.out, R8, RSP, 472); // cur_off
        emit_load_mem(&mut self.out, R12, RSP, 456);
        self.emit_and_ri32(R12, -64); // full_bytes
        emit_cmp_rr(&mut self.out, R8, R12);
        let j_use_pad = self.emit_jcc_rel32(0x83); // jae -> pad blocks
        emit_load_mem(&mut self.out, RBX, RSP, 448);
        emit_add_rr(&mut self.out, RBX, R8);
        self.emit_add_ri32(R8, 64);
        emit_store_mem(&mut self.out, RSP, 472, R8);
        let j_have_blk = emit_jmp_rel32(&mut self.out);

        let use_pad_p = self.out.len();
        self.patch_rel32(j_use_pad, use_pad_p);
        emit_load_mem(&mut self.out, R8, RSP, 488); // pad_off
        emit_load_mem(&mut self.out, R9, RSP, 480); // pad_bytes
        emit_cmp_rr(&mut self.out, R8, R9);
        let j_all_done = self.emit_jcc_rel32(0x83); // jae -> finished!
        emit_mov_rr(&mut self.out, RBX, RSP);
        self.emit_add_ri32(RBX, 320);
        emit_add_rr(&mut self.out, RBX, R8);
        self.emit_add_ri32(R8, 64);
        emit_store_mem(&mut self.out, RSP, 488, R8);

        let have_blk_p = self.out.len();
        self.patch_rel32(j_have_blk, have_blk_p);

        // 1. Load W[0..16] from `[rbx + i*4]` (big-endian -> host u32 via `bswap32`)
        emit_mov_ri64(&mut self.out, R10, 0);
        let w16_lp = self.out.len();
        self.emit_cmp_ri32(R10, 64);
        let j_w16_done = self.emit_jcc_rel32(0x83);
        emit_load_u32_sib(&mut self.out, RAX, RBX, R10);
        emit_bswap32(&mut self.out, RAX);
        emit_store_u32_sib(&mut self.out, RSP, R10, RAX);
        self.emit_add_ri32(R10, 4);
        let j_w16_b = emit_jmp_rel32(&mut self.out);
        self.patch_rel32(j_w16_b, w16_lp);
        let w16_done = self.out.len();
        self.patch_rel32(j_w16_done, w16_done);

        // 2. Extend W[16..64]: W[i] = W[i-16] + s0(W[i-15]) + W[i-7] + s1(W[i-2])
        emit_mov_ri64(&mut self.out, R10, 64); // byte offset = 16 * 4
        let w64_lp = self.out.len();
        self.emit_cmp_ri32(R10, 256);
        let j_w64_done = self.emit_jcc_rel32(0x83);
        // s0(W[i-15]) -> RAX
        emit_mov_rr(&mut self.out, R11, R10);
        self.emit_add_ri32(R11, -60);
        emit_load_u32_sib(&mut self.out, RAX, RSP, R11);
        self.emit_mov32_rr(RDX, RAX);
        self.emit_mov32_rr(RCX, RAX);
        self.emit_ror32_imm(RAX, 7);
        self.emit_ror32_imm(RDX, 18);
        self.emit_shr32_imm(RCX, 3);
        self.emit_xor32_rr(RAX, RDX);
        self.emit_xor32_rr(RAX, RCX);
        // + W[i-16]
        emit_mov_rr(&mut self.out, R11, R10);
        self.emit_add_ri32(R11, -64);
        emit_load_u32_sib(&mut self.out, RDX, RSP, R11);
        self.emit_add32_rr(RAX, RDX);
        // + W[i-7]
        emit_mov_rr(&mut self.out, R11, R10);
        self.emit_add_ri32(R11, -28);
        emit_load_u32_sib(&mut self.out, RDX, RSP, R11);
        self.emit_add32_rr(RAX, RDX);
        // + s1(W[i-2])
        emit_mov_rr(&mut self.out, R11, R10);
        self.emit_add_ri32(R11, -8);
        emit_load_u32_sib(&mut self.out, R8, RSP, R11);
        self.emit_mov32_rr(RDX, R8);
        self.emit_mov32_rr(RCX, R8);
        self.emit_ror32_imm(R8, 17);
        self.emit_ror32_imm(RDX, 19);
        self.emit_shr32_imm(RCX, 10);
        self.emit_xor32_rr(R8, RDX);
        self.emit_xor32_rr(R8, RCX);
        self.emit_add32_rr(RAX, R8);
        emit_store_u32_sib(&mut self.out, RSP, R10, RAX);
        self.emit_add_ri32(R10, 4);
        let j_w64_b = emit_jmp_rel32(&mut self.out);
        self.patch_rel32(j_w64_b, w64_lp);
        let w64_done = self.out.len();
        self.patch_rel32(j_w64_done, w64_done);

        // 3. Copy H[0..8] -> a..h at `[rsp + 288..320]`
        emit_mov_rr(&mut self.out, RSI, RSP);
        self.emit_add_ri32(RSI, 256);
        emit_mov_rr(&mut self.out, RDI, RSP);
        self.emit_add_ri32(RDI, 288);
        emit_mov_ri64(&mut self.out, RCX, 32);
        self.emit_rep_movsb();

        // 4. 64 compression rounds (`r10 = 0, 4, ..., 252`), `r15 = &SHA256_K`
        self.lea_rodata(R15, self.sha_k_off);
        emit_mov_rr(&mut self.out, R14, RSP);
        self.emit_add_ri32(R14, 288); // &a..h
        emit_mov_ri64(&mut self.out, R10, 0);
        let rlp = self.out.len();
        self.emit_cmp_ri32(R10, 256);
        let j_rdone = self.emit_jcc_rel32(0x83);

        // Load e=[r14+16], f=[r14+20], g=[r14+24], h=[r14+28]
        emit_mov_ri64(&mut self.out, R11, 16);
        emit_load_u32_sib(&mut self.out, RAX, R14, R11); // e
        self.emit_mov32_rr(RDX, RAX);
        self.emit_mov32_rr(RCX, RAX);
        self.emit_ror32_imm(RAX, 6);
        self.emit_ror32_imm(RDX, 11);
        self.emit_ror32_imm(RCX, 25);
        self.emit_xor32_rr(RAX, RDX);
        self.emit_xor32_rr(RAX, RCX); // S1(e) in RAX
        // ch = (e & f) ^ (~e & g) -> R8
        emit_load_u32_sib(&mut self.out, R8, R14, R11); // e
        emit_mov_ri64(&mut self.out, R11, 20);
        emit_load_u32_sib(&mut self.out, R9, R14, R11); // f
        self.emit_mov32_rr(RDX, R8);
        self.emit_and32_rr(R8, R9);
        self.emit_not32(RDX);
        emit_mov_ri64(&mut self.out, R11, 24);
        emit_load_u32_sib(&mut self.out, R9, R14, R11); // g
        self.emit_and32_rr(RDX, R9);
        self.emit_xor32_rr(R8, RDX); // ch
        // temp1 = h + S1 + ch + K[i] + W[i] -> R12
        emit_mov_ri64(&mut self.out, R11, 28);
        emit_load_u32_sib(&mut self.out, R12, R14, R11); // h
        self.emit_add32_rr(R12, RAX);
        self.emit_add32_rr(R12, R8);
        emit_load_u32_sib(&mut self.out, RAX, R15, R10); // K[i]
        self.emit_add32_rr(R12, RAX);
        emit_load_u32_sib(&mut self.out, RAX, RSP, R10); // W[i]
        self.emit_add32_rr(R12, RAX);

        // S0(a) -> RAX
        emit_mov_ri64(&mut self.out, R11, 0);
        emit_load_u32_sib(&mut self.out, RAX, R14, R11); // a
        self.emit_mov32_rr(RDX, RAX);
        self.emit_mov32_rr(RCX, RAX);
        self.emit_ror32_imm(RAX, 2);
        self.emit_ror32_imm(RDX, 13);
        self.emit_ror32_imm(RCX, 22);
        self.emit_xor32_rr(RAX, RDX);
        self.emit_xor32_rr(RAX, RCX);
        // maj = (a & b) ^ (a & c) ^ (b & c) -> R13
        emit_load_u32_sib(&mut self.out, R8, R14, R11); // a
        emit_mov_ri64(&mut self.out, R11, 4);
        emit_load_u32_sib(&mut self.out, R9, R14, R11); // b
        emit_mov_ri64(&mut self.out, R11, 8);
        emit_load_u32_sib(&mut self.out, RCX, R14, R11); // c
        self.emit_mov32_rr(R13, R8);
        self.emit_and32_rr(R13, R9);
        self.emit_mov32_rr(RDX, R8);
        self.emit_and32_rr(RDX, RCX);
        self.emit_xor32_rr(R13, RDX);
        self.emit_mov32_rr(RDX, R9);
        self.emit_and32_rr(RDX, RCX);
        self.emit_xor32_rr(R13, RDX);
        self.emit_add32_rr(R13, RAX); // temp2 = S0 + maj

        // Rotate working vars: h=g, g=f, f=e, e=d+temp1, d=c, c=b, b=a, a=temp1+temp2
        for idx in (0..7).rev() {
            let src_off = (idx * 4) as i64;
            let dst_off = ((idx + 1) * 4) as i64;
            emit_mov_ri64(&mut self.out, R11, src_off);
            emit_load_u32_sib(&mut self.out, RAX, R14, R11);
            if idx == 3 {
                // e = d + temp1
                self.emit_add32_rr(RAX, R12);
            }
            emit_mov_ri64(&mut self.out, R11, dst_off);
            emit_store_u32_sib(&mut self.out, R14, R11, RAX);
        }
        self.emit_add32_rr(R12, R13);
        emit_mov_ri64(&mut self.out, R11, 0);
        emit_store_u32_sib(&mut self.out, R14, R11, R12);

        self.emit_add_ri32(R10, 4);
        let j_rb = emit_jmp_rel32(&mut self.out);
        self.patch_rel32(j_rb, rlp);
        let rdone_p = self.out.len();
        self.patch_rel32(j_rdone, rdone_p);

        // 5. Add a..h into H[0..8]
        emit_mov_rr(&mut self.out, R13, RSP);
        self.emit_add_ri32(R13, 256); // &H
        for idx in 0..8 {
            emit_mov_ri64(&mut self.out, R11, (idx * 4) as i64);
            emit_load_u32_sib(&mut self.out, RAX, R13, R11);
            emit_load_u32_sib(&mut self.out, RDX, R14, R11);
            self.emit_add32_rr(RAX, RDX);
            emit_store_u32_sib(&mut self.out, R13, R11, RAX);
        }

        let j_next_blk = emit_jmp_rel32(&mut self.out);
        self.patch_rel32(j_next_blk, blk_lp);

        // 6. Write H[0..8] big-endian to `dst_ptr`
        let all_done_p = self.out.len();
        self.patch_rel32(j_all_done, all_done_p);
        emit_mov_rr(&mut self.out, R13, RSP);
        self.emit_add_ri32(R13, 256);
        emit_load_mem(&mut self.out, R14, RSP, 464); // dst_ptr
        for idx in 0..8 {
            emit_mov_ri64(&mut self.out, R11, (idx * 4) as i64);
            emit_load_u32_sib(&mut self.out, RAX, R13, R11);
            emit_bswap32(&mut self.out, RAX);
            emit_store_u32_sib(&mut self.out, R14, R11, RAX);
        }

        emit_mov_ri64(&mut self.out, RAX, 0);
        emit_add_rsp_imm32(&mut self.out, 512);
        emit_pop(&mut self.out, R15);
        emit_pop(&mut self.out, R14);
        emit_pop(&mut self.out, R13);
        emit_pop(&mut self.out, R12);
        emit_pop(&mut self.out, RBX);
        emit_pop(&mut self.out, RBP);
        emit_ret(&mut self.out);
        start
    }

    /// `RT_PAR_FOR(rdi = n_threads, rsi = fn_ptr, rdx = ctx_ptr) -> rax = 0`
    /// Uses real Linux `SYS_clone` (`CLONE_VM|CLONE_FS|CLONE_FILES|CLONE_SIGHAND|CLONE_THREAD|CLONE_CHILD_CLEARTID`)
    /// + `SYS_futex(FUTEX_WAIT)` so all workers execute in parallel across x86-64 cores!
    fn emit_par_for(&mut self) -> u32 {
        let start = self.align16();
        emit_push(&mut self.out, RBP);
        emit_mov_rr(&mut self.out, RBP, RSP);
        emit_push(&mut self.out, RBX);
        emit_push(&mut self.out, R12);
        emit_push(&mut self.out, R13);
        emit_push(&mut self.out, R14);
        emit_push(&mut self.out, R15);
        // Stack: `[rsp + 0..768]` = 32 * 24-byte `ParTask{tid, n, ctx}`
        //        `[rsp + 768..1024]` = 32 * 8-byte `futex_tid` words (4B aligned, init to 1, kernel clears+wakes on exit!)
        //        `[rsp + 1024..1048]` = pad -> 1048B (entry 8 + 6 pushes 48 + 1048 = 1104 = 16*69!)
        emit_sub_rsp_imm32(&mut self.out, 1048);

        // Clamp n_threads to [1, 32]
        emit_mov_rr(&mut self.out, RBX, RDI); // n_threads
        self.emit_cmp_ri32(RBX, 1);
        let j_ge1 = self.emit_jcc_rel32(0x8d);
        emit_mov_ri64(&mut self.out, RBX, 1);
        let ge1_p = self.out.len();
        self.patch_rel32(j_ge1, ge1_p);
        self.emit_cmp_ri32(RBX, 32);
        let j_le32 = self.emit_jcc_rel32(0x8e);
        emit_mov_ri64(&mut self.out, RBX, 32);
        let le32_p = self.out.len();
        self.patch_rel32(j_le32, le32_p);
        emit_mov_rr(&mut self.out, R12, RSI); // fn_ptr
        emit_mov_rr(&mut self.out, R13, RDX); // ctx_ptr

        // Spawn workers `tid = 1 .. n_threads - 1` via `SYS_clone` (main thread runs `tid = 0` directly!)
        emit_mov_ri64(&mut self.out, R14, 1);
        let sp_lp = self.out.len();
        emit_cmp_rr(&mut self.out, R14, RBX);
        let j_run0 = self.emit_jcc_rel32(0x83); // jae -> run tid 0

        // Fill `ParTask` at `rsp + r14 * 24`
        emit_mov_rr(&mut self.out, R15, R14);
        emit_mov_ri64(&mut self.out, R8, 24);
        emit_imul_rr(&mut self.out, R15, R8);
        emit_add_rr(&mut self.out, R15, RSP);
        emit_store_mem(&mut self.out, R15, 0, R14);
        emit_store_mem(&mut self.out, R15, 8, RBX);
        emit_store_mem(&mut self.out, R15, 16, R13);

        // Set `futex_word[r14] = 1` at `rsp + 768 + r14 * 8`
        emit_mov_rr(&mut self.out, R10, R14);
        emit_mov_ri64(&mut self.out, RCX, 3);
        emit_shl_cl(&mut self.out, R10);
        self.emit_add_ri32(R10, 768);
        emit_add_rr(&mut self.out, R10, RSP);
        emit_mov_ri64(&mut self.out, R8, 1);
        emit_store_mem(&mut self.out, R10, 0, R8);

        // Allocate 2 MiB thread stack via `mmap` (lazy pages!)
        emit_push(&mut self.out, R10); // save &futex_word
        emit_mov_ri64(&mut self.out, RDI, 0);
        emit_mov_ri64(&mut self.out, RSI, 2 * 1024 * 1024);
        emit_mov_ri64(&mut self.out, RDX, 3);
        emit_mov_ri64(&mut self.out, R10, 0x22);
        emit_mov_ri64(&mut self.out, R8, -1);
        emit_mov_ri64(&mut self.out, R9, 0);
        emit_mov_ri64(&mut self.out, RAX, 9); // SYS_mmap
        emit_syscall(&mut self.out);
        emit_pop(&mut self.out, R10); // restore &futex_word

        // Child stack top = rax + 2 MiB - 16 (16B aligned).
        // Push `(fn_ptr, &ParTask)` onto child stack so child pops them cleanly!
        emit_mov_rr(&mut self.out, RSI, RAX);
        self.emit_add_ri32(RSI, 2 * 1024 * 1024 - 16);
        emit_store_mem(&mut self.out, RSI, 0, R12); // fn_ptr
        emit_store_mem(&mut self.out, RSI, 8, R15); // &ParTask

        // SYS_clone(flags = 0x00210f00, child_stack = rsi, ptid = 0, ctid = r10, tls = 0)
        // CLONE_VM(0x100)|CLONE_FS(0x200)|CLONE_FILES(0x400)|CLONE_SIGHAND(0x800)|
        // CLONE_THREAD(0x10000)|CLONE_CHILD_CLEARTID(0x200000) = 0x00210f00!
        emit_mov_ri64(&mut self.out, RDI, 0x0021_0f00);
        emit_mov_ri64(&mut self.out, RDX, 0);
        emit_mov_ri64(&mut self.out, R8, 0);
        emit_mov_ri64(&mut self.out, RAX, 56); // SYS_clone
        emit_syscall(&mut self.out);
        self.emit_cmp_ri32(RAX, 0);
        let j_parent = self.emit_jcc_rel32(0x85); // jne -> parent continues

        // ── Child thread execution ──
        emit_pop(&mut self.out, RAX); // fn_ptr
        emit_pop(&mut self.out, RDI); // &ParTask
        emit_call_reg(&mut self.out, RAX);
        // SYS_exit(0) (terminates THIS thread only + kernel clears `ctid` and calls `futex_wake`!)
        emit_mov_ri64(&mut self.out, RDI, 0);
        emit_mov_ri64(&mut self.out, RAX, 60); // SYS_exit (single thread!)
        emit_syscall(&mut self.out);

        // ── Parent continues spawning ──
        let parent_p = self.out.len();
        self.patch_rel32(j_parent, parent_p);
        self.emit_add_ri32(R14, 1);
        let j_sp_b = emit_jmp_rel32(&mut self.out);
        self.patch_rel32(j_sp_b, sp_lp);

        // ── Main thread executes `tid = 0` directly! ──
        let run0_p = self.out.len();
        self.patch_rel32(j_run0, run0_p);
        emit_mov_ri64(&mut self.out, R8, 0);
        emit_store_mem(&mut self.out, RSP, 0, R8);
        emit_store_mem(&mut self.out, RSP, 8, RBX);
        emit_store_mem(&mut self.out, RSP, 16, R13);
        emit_mov_rr(&mut self.out, RDI, RSP);
        emit_call_reg(&mut self.out, R12);

        // ── Join workers `1 .. n_threads - 1` via `SYS_futex(FUTEX_WAIT)` ──
        emit_mov_ri64(&mut self.out, R14, 1);
        let j_lp = self.out.len();
        emit_cmp_rr(&mut self.out, R14, RBX);
        let j_done = self.emit_jcc_rel32(0x83);
        emit_mov_rr(&mut self.out, R15, R14);
        emit_mov_ri64(&mut self.out, RCX, 3);
        emit_shl_cl(&mut self.out, R15);
        self.emit_add_ri32(R15, 768);
        emit_add_rr(&mut self.out, R15, RSP);

        let wait_lp = self.out.len();
        // Load 32-bit `futex_word` (kernel clears low 32 bits of `ctid` on thread exit!)
        emit_mov_ri64(&mut self.out, R8, 0);
        emit_load_u32_sib(&mut self.out, RDX, R15, R8);
        self.emit_cmp_ri32(RDX, 0);
        let j_joined = self.emit_jcc_rel32(0x84); // je -> worker exited!
        // SYS_futex(uaddr=r15, FUTEX_WAIT=0, val=edx, timeout=0, 0, 0)
        emit_mov_rr(&mut self.out, RDI, R15);
        emit_mov_ri64(&mut self.out, RSI, 0);
        emit_mov_ri64(&mut self.out, R10, 0);
        emit_mov_ri64(&mut self.out, R8, 0);
        emit_mov_ri64(&mut self.out, R9, 0);
        emit_mov_ri64(&mut self.out, RAX, 202); // SYS_futex
        emit_syscall(&mut self.out);
        let j_w_b = emit_jmp_rel32(&mut self.out);
        self.patch_rel32(j_w_b, wait_lp);

        let joined_p = self.out.len();
        self.patch_rel32(j_joined, joined_p);
        self.emit_add_ri32(R14, 1);
        let j_jb = emit_jmp_rel32(&mut self.out);
        self.patch_rel32(j_jb, j_lp);

        let done_p = self.out.len();
        self.patch_rel32(j_done, done_p);
        emit_mov_ri64(&mut self.out, RAX, 0);
        emit_add_rsp_imm32(&mut self.out, 1048);
        emit_pop(&mut self.out, R15);
        emit_pop(&mut self.out, R14);
        emit_pop(&mut self.out, R13);
        emit_pop(&mut self.out, R12);
        emit_pop(&mut self.out, RBX);
        emit_pop(&mut self.out, RBP);
        emit_ret(&mut self.out);
        start
    }
}

/// Emit the complete self-contained static Linux x86-64 syscall runtime.
pub fn emit_standalone_x86_64_runtime() -> EmittedX86Runtime {
    let mut asm = X86RtAsm::new();
    let mut rt_offsets = [u32::MAX; RT_COUNT];

    asm.alloc_raw_off = asm.emit_alloc_raw();
    asm.ensure_off = asm.emit_buf_ensure();
    asm.cstr_copy_off = asm.emit_copy_cstr();

    rt_offsets[RT_ALLOC_CTOR as usize] = asm.emit_alloc_ctor();
    rt_offsets[RT_ALLOC_CLOSURE as usize] = asm.emit_alloc_closure();
    let noop = asm.emit_noop_zero();
    rt_offsets[RT_RC_DUP as usize] = noop;
    rt_offsets[RT_RC_DROP as usize] = noop;
    rt_offsets[RT_BUF_NEW as usize] = asm.emit_buf_new();
    rt_offsets[RT_BUF_PUSH_U8 as usize] = asm.emit_buf_push_int(1, false);
    rt_offsets[RT_BUF_PUSH_U16 as usize] = asm.emit_buf_push_int(2, false);
    rt_offsets[RT_BUF_PUSH_U32 as usize] = asm.emit_buf_push_int(4, false);
    rt_offsets[RT_BUF_PUSH_U64 as usize] = asm.emit_buf_push_int(8, false);
    rt_offsets[RT_BUF_PUSH_U32_BE as usize] = asm.emit_buf_push_int(4, true);
    rt_offsets[RT_BUF_PUSH_U64_BE as usize] = asm.emit_buf_push_int(8, true);
    rt_offsets[RT_BUF_PUSH_ZEROS as usize] = asm.emit_buf_push_zeros();
    rt_offsets[RT_MEMMOVE as usize] = asm.emit_memmove();
    rt_offsets[RT_BUF_PUSH_BUF as usize] = asm.emit_buf_push_buf();
    rt_offsets[RT_BUF_FREE as usize] = noop;
    rt_offsets[RT_BUF_COMPARE as usize] = asm.emit_buf_compare();
    rt_offsets[RT_BUF_EQ as usize] = asm.emit_buf_eq();
    rt_offsets[RT_BUF_SLICE_EQ as usize] = asm.emit_buf_slice_eq();
    rt_offsets[RT_BUF_FNV1A as usize] = asm.emit_buf_fnv1a();
    rt_offsets[RT_STR_TO_BUF as usize] = asm.emit_str_to_buf();
    rt_offsets[RT_BUF_PUSH_STR as usize] = asm.emit_buf_push_str();
    rt_offsets[RT_CLI_ARGC as usize] = asm.emit_cli_argc();
    rt_offsets[RT_CLI_ARGV as usize] = asm.emit_cli_argv();
    rt_offsets[RT_FS_READ_FILE as usize] = asm.emit_fs_read_file();
    rt_offsets[RT_FS_WRITE_FILE as usize] = asm.emit_fs_write(0o644);
    rt_offsets[RT_FS_WRITE_EXEC as usize] = asm.emit_fs_write(0o755);
    rt_offsets[RT_MAP_PACKAGE as usize] = asm.emit_map_package();
    rt_offsets[RT_IO_READ as usize] = asm.emit_io_read();
    rt_offsets[RT_IO_WRITE as usize] = asm.emit_io_write();
    rt_offsets[RT_IO_PRINT_BUF as usize] = asm.emit_io_print_buf(1);
    rt_offsets[RT_IO_EPRINT_BUF as usize] = asm.emit_io_print_buf(2);
    rt_offsets[RT_IO_PRINT_INT as usize] = asm.emit_io_print_int();
    rt_offsets[RT_SHA256_PAGE as usize] = asm.emit_sha256_page();
    rt_offsets[RT_TIME_NOW_NS as usize] = asm.emit_time_now_ns();
    rt_offsets[RT_PAR_FOR as usize] = asm.emit_par_for();
    rt_offsets[RT_SYS_EXIT as usize] = asm.emit_sys_exit();
    rt_offsets[RT_BUF_SET_LEN as usize] = asm.emit_buf_set_len();
    rt_offsets[RT_BUF_RESIZE_ZERO as usize] = asm.emit_buf_resize_zero();
    asm.align16();

    EmittedX86Runtime {
        bytes: asm.out,
        relocs: asm.relocs,
        rodata: asm.rodata,
        rt_offsets,
        alloc_raw_off: asm.alloc_raw_off,
    }
}
