//! Built-in Self-Contained AArch64 Runtime Library Emitter for Standalone Mach-O Executables.
//!
//! Emits compact, PIE-clean ARM64 machine code for Perceus heap blocks, flat `ByteBuf`s,
//! FNV-1a hashing, POSIX file I/O (including atomic fresh-inode `0o755` executable writes),
//! `argc`/`argv`, Apple Silicon hardware `CC_SHA256`, monotonic nanosecond timers, and
//! multi-threaded `pthread` parallel execution — linking ONLY `/usr/lib/libSystem.B.dylib`!

mod arena;
mod platform;
use crate::aarch64::*;
use crate::runtime_abi::*;

const X0: u32 = 0;
const X1: u32 = 1;
const X2: u32 = 2;
const X3: u32 = 3;
const X4: u32 = 4;
const X9: u32 = 9;
const X10: u32 = 10;
const X11: u32 = 11;
const X12: u32 = 12;
const X19: u32 = 19;
const X20: u32 = 20;
const X21: u32 = 21;
const X22: u32 = 22;
const X23: u32 = 23;
const X24: u32 = 24;
const X29: u32 = 29;
const X30: u32 = 30;
const SP: u32 = 31;
const XZR: u32 = 31;

/// Offsets of `__DATA` runtime globals.
pub const DATA_OFF_ARGC: u32 = 0;
pub const DATA_OFF_ARGV: u32 = 8;
pub const DATA_OFF_ARENA_KEY: u32 = 16;

/// Built-in runtime image ready to append to `__text`.
pub struct EmittedRuntime {
    pub words: Vec<u32>,
    pub relocs: Vec<CodeReloc>,
    /// Word offset inside `words` for each `RT_*` helper (`u32::MAX` if unused).
    pub rt_offsets: [u32; RT_COUNT],
}

struct RtAsm<'a> {
    words: Vec<u32>,
    relocs: Vec<CodeReloc>,
    imports: &'a mut DynamicImportTable,
    // Internal helper word offsets
    scoped_alloc: Option<u32>,
    ensure_off: u32,
    cstr_copy_off: u32,
}

impl<'a> RtAsm<'a> {
    fn new(imports: &'a mut DynamicImportTable) -> Self {
        Self {
            words: Vec::with_capacity(2048),
            relocs: Vec::with_capacity(128),
            imports,
            scoped_alloc: None,
            ensure_off: 0,
            cstr_copy_off: 0,
        }
    }

    fn align16(&mut self) -> u32 {
        while (self.words.len() & 3) != 0 {
            self.words.push(enc_nop());
        }
        self.words.len() as u32
    }

    fn push(&mut self, w: u32) {
        self.words.push(w);
    }

    fn bl_extern(&mut self, c_sym: &str) {
        let sym_id = self.imports.add_import(c_sym, 1);
        let widx = self.words.len() as u32;
        self.words.push(enc_bl(0));
        self.relocs.push(CodeReloc {
            word_idx: widx,
            target_id: sym_id,
            kind: RELOC_BL26_EXTERN,
        });
    }

    fn bl_local(&mut self, target_word: u32) {
        let cur = self.words.len() as i64;
        let delta = (target_word as i64 - cur) as i32;
        self.words.push(enc_bl(delta));
    }

    fn adrp_data(&mut self, rd: u32, data_off: u32) {
        let widx = self.words.len() as u32;
        self.words.push(enc_adrp(rd, 0));
        self.words.push(enc_add_imm(rd, rd, 0));
        self.relocs.push(CodeReloc {
            word_idx: widx,
            target_id: data_off,
            kind: RELOC_DATA_ADRP_ADD,
        });
    }

    fn prologue(&mut self, frame_bytes: i32, save_pairs: usize) {
        if frame_bytes <= 504 {
            self.push(enc_stp_pre(X29, X30, SP, -frame_bytes));
        } else {
            self.push(enc_sub_imm(SP, SP, frame_bytes as u32));
            self.push(enc_str_uoff(X29, SP, 0));
            self.push(enc_str_uoff(X30, SP, 8));
        }
        self.push(enc_mov_sp(X29, SP));
        for p in 0..save_pairs {
            let r1 = 19 + (p as u32) * 2;
            let off = 16 + (p as u32) * 16;
            self.push(enc_str_uoff(r1, SP, off));
            self.push(enc_str_uoff(r1 + 1, SP, off + 8));
        }
    }

    fn epilogue(&mut self, frame_bytes: i32, save_pairs: usize) {
        for p in 0..save_pairs {
            let r1 = 19 + (p as u32) * 2;
            let off = 16 + (p as u32) * 16;
            self.push(enc_ldr_uoff(r1, SP, off));
            self.push(enc_ldr_uoff(r1 + 1, SP, off + 8));
        }
        if frame_bytes <= 504 {
            self.push(enc_ldp_post(X29, X30, SP, frame_bytes));
        } else {
            self.push(enc_ldr_uoff(X29, SP, 0));
            self.push(enc_ldr_uoff(X30, SP, 8));
            self.push(enc_add_imm(SP, SP, frame_bytes as u32));
        }
        self.push(enc_ret());
    }

    /// Internal: `__rt_buf_ensure(x0 = buf, x1 = extra)` — ensures `cap >= len + extra`, preserves `x0 = buf`.
    fn emit_buf_ensure(&mut self) -> u32 {
        let start = self.align16();
        // Fast check without touching stack!
        self.push(enc_ldr_uoff(X9, X0, 8));   // x9 = len
        self.push(enc_add_reg(X10, X9, X1));  // x10 = need = len + extra
        self.push(enc_ldr_uoff(X11, X0, 16)); // x11 = cap
        self.push(enc_cmp_reg(X10, X11));     // need <= cap?
        self.push(enc_b_cond(COND_HI, 2));    // if need > cap, slow path
        self.push(enc_ret());                 // fast return!

        // Slow path: save x19..x22
        self.prologue(48, 2);
        self.push(enc_mov_reg(X19, X0));      // x19 = buf
        self.push(enc_mov_reg(X20, X10));     // x20 = need
        self.push(enc_mov_reg(X21, X11));     // x21 = old_cap
        // new_cap = max(old_cap * 2, 64); while new_cap < need { new_cap *= 2 }
        self.push(enc_add_reg(X22, X21, X21));
        self.push(enc_cmp_imm(X22, 64));
        self.push(enc_b_cond(COND_HS, 2));
        self.push(enc_movz(X22, 64, 0));
        let loop_pos = self.words.len() as i64;
        self.push(enc_cmp_reg(X22, X20));
        self.push(enc_b_cond(COND_HS, 3));
        self.push(enc_add_reg(X22, X22, X22));
        let back = (loop_pos - self.words.len() as i64) as i32;
        self.push(enc_b(back));

        // If old_cap == 0 (read-only view): malloc(new_cap) + memcpy(new, old, len)
        let br_realloc = self.words.len();
        self.push(enc_cbnz(X21, 0));
        self.push(enc_mov_reg(X0, X22));
        self.bl_extern("malloc");
        self.push(enc_mov_reg(X20, X0)); // new_ptr
        self.push(enc_ldr_uoff(X1, X19, 0)); // old_ptr
        self.push(enc_ldr_uoff(X2, X19, 8)); // len
        let br_skip_cp = self.words.len();
        self.push(enc_cbz(X2, 0));
        self.push(enc_mov_reg(X0, X20));
        self.bl_extern("memcpy");
        let after_cp = self.words.len();
        self.words[br_skip_cp] = enc_cbz(X2, (after_cp as i64 - br_skip_cp as i64) as i32);
        self.push(enc_mov_reg(X0, X20));
        let br_done = self.words.len();
        self.push(enc_b(0));

        // Realloc path
        let realloc_pos = self.words.len();
        self.words[br_realloc] = enc_cbnz(X21, (realloc_pos as i64 - br_realloc as i64) as i32);
        self.push(enc_ldr_uoff(X0, X19, 0));
        self.push(enc_mov_reg(X1, X22));
        self.bl_extern("realloc");

        let done_pos = self.words.len();
        self.words[br_done] = enc_b((done_pos as i64 - br_done as i64) as i32);
        self.push(enc_str_uoff(X0, X19, 0));
        self.push(enc_str_uoff(X22, X19, 16));
        self.push(enc_mov_reg(X0, X19));
        self.epilogue(48, 2);
        start
    }

    /// Internal: `__rt_copy_cstr(x0 = buf, x1 = dst_stack_ptr, x2 = max_len)` -> copies NUL-terminated path!
    fn emit_copy_cstr(&mut self) -> u32 {
        let start = self.align16();
        self.push(enc_ldr_uoff(X9, X0, 0));  // src data
        self.push(enc_ldr_uoff(X10, X0, 8)); // len
        self.push(enc_sub_imm(X11, X2, 1));
        self.push(enc_cmp_reg(X10, X11));
        self.push(enc_b_cond(COND_LS, 2));
        self.push(enc_mov_reg(X10, X11));
        self.push(enc_movz(X12, 0, 0));
        let lp = self.words.len() as i64;
        self.push(enc_cmp_reg(X12, X10));
        self.push(enc_b_cond(COND_HS, 5));
        self.push(enc_ldrb_reg(X11, X9, X12));
        self.push(enc_strb_reg(X11, X1, X12));
        self.push(enc_add_imm(X12, X12, 1));
        self.push(enc_b((lp - self.words.len() as i64) as i32));
        self.push(enc_strb_reg(XZR, X1, X10));
        self.push(enc_mov_reg(X0, X10)); // return copied length
        self.push(enc_ret());
        start
    }

    fn emit_alloc_ctor(&mut self) -> u32 {
        // (x0 = size_bytes, x1 = tag, x2 = ptr_mask) -> payload_ptr
        let start = self.align16();
        self.prologue(48, 2);
        self.push(enc_cmp_imm(X0, 8));
        self.push(enc_b_cond(COND_HS, 2));
        self.push(enc_movz(X0, 8, 0));
        // align up to 8
        self.push(enc_add_imm(X19, X0, 7));
        self.push(enc_movz(X9, 7, 0));
        self.push(enc_mvn(X9, X9));
        self.push(enc_and_reg(X19, X19, X9)); // x19 = payload_bytes
        self.push(enc_mov_reg(X20, X1));      // x20 = tag
        self.push(enc_mov_reg(X21, X2));      // x21 = ptr_mask
        self.push(enc_add_imm(X1, X19, 16));
        self.allocate_block();
        // meta = (1 << 56) | ((payload_bytes >> 3) << 48) | ((ptr_mask & 0xffffff) << 24) | (tag & 0xffffff)
        self.push(enc_and_mask24(X9, X20));
        self.push(enc_and_mask24(X10, X21));
        self.push(enc_movz(X11, 24, 0));
        self.push(enc_lslv(X10, X10, X11));
        self.push(enc_orr_reg(X9, X9, X10));
        self.push(enc_movz(X11, 3, 0));
        self.push(enc_lsrv(X10, X19, X11));
        self.push(enc_movz(X11, 48, 0));
        self.push(enc_lslv(X10, X10, X11));
        self.push(enc_orr_reg(X9, X9, X10));
        self.push(enc_movz(X10, 1, 0));
        self.push(enc_movz(X11, 56, 0));
        self.push(enc_lslv(X10, X10, X11));
        self.push(enc_orr_reg(X9, X9, X10));
        self.push(enc_str_uoff(X9, X0, 8));
        self.push(enc_add_imm(X0, X0, 16));
        self.epilogue(48, 2);
        start
    }

    fn emit_alloc_closure(&mut self) -> u32 {
        // (x0 = fn_ptr, x1 = arity, x2 = env_words, x3 = mask) -> payload_ptr
        let start = self.align16();
        self.prologue(48, 2);
        self.push(enc_mov_reg(X19, X0)); // fn_ptr
        self.push(enc_mov_reg(X20, X1)); // arity
        self.push(enc_add_imm(X21, X2, 2)); // total_words = 2 + env_words
        self.push(enc_movz(X9, 3, 0));
        self.push(enc_lslv(X1, X21, X9)); // payload_bytes
        self.push(enc_add_imm(X1, X1, 16));
        self.allocate_block();
        self.push(enc_movz(X9, 2, 0));
        self.push(enc_movz(X10, 56, 0));
        self.push(enc_lslv(X9, X9, X10));
        self.push(enc_str_uoff(X9, X0, 8));
        self.push(enc_add_imm(X0, X0, 16));
        self.push(enc_str_uoff(X19, X0, 0));
        self.push(enc_str_uoff(X20, X0, 8));
        self.epilogue(48, 2);
        start
    }

    fn emit_rc_dup(&mut self) -> u32 {
        let start = self.align16();
        self.push(enc_cmp_imm_lsl12(X0, 1));
        self.push(enc_b_cond(COND_LO, 5));
        self.push(enc_ldur(X9, X0, -16));
        self.push(enc_cmp_imm(X9, 0));
        self.push(enc_b_cond(COND_LE, 3));
        self.push(enc_add_imm(X9, X9, 1));
        self.push(enc_stur(X9, X0, -16));
        self.push(enc_ret());
        start
    }

    fn emit_rc_drop(&mut self) -> u32 {
        let start = self.align16();
        self.push(enc_cmp_imm_lsl12(X0, 1));
        self.push(enc_b_cond(COND_HS, 2));
        self.push(enc_ret());
        self.push(enc_ldur(X9, X0, -16));
        self.push(enc_cbnz(X9, 2)); // zero RC belongs to the enclosing arena
        self.push(enc_ret());
        self.push(enc_cmp_imm(X9, 1));
        self.push(enc_b_cond(COND_GT, 2));
        self.push(enc_b(4));
        self.push(enc_sub_imm(X9, X9, 1));
        self.push(enc_stur(X9, X0, -16));
        self.push(enc_ret());
        // rc == 1 -> free(ptr - 16)
        self.prologue(16, 0);
        self.push(enc_sub_imm(X0, X0, 16));
        self.bl_extern("free");
        self.epilogue(16, 0);
        start
    }

    fn emit_buf_new(&mut self) -> u32 {
        let start = self.align16();
        self.prologue(32, 1);
        self.push(enc_mov_reg(X19, X0));
        self.push(enc_cmp_imm(X19, 64));
        self.push(enc_b_cond(COND_HS, 2));
        self.push(enc_movz(X19, 64, 0));
        self.push(enc_movz(X0, 24, 0));
        self.bl_extern("malloc");
        self.push(enc_mov_reg(X20, X0));
        self.push(enc_mov_reg(X0, X19));
        self.bl_extern("malloc");
        self.push(enc_str_uoff(X0, X20, 0));
        self.push(enc_str_uoff(XZR, X20, 8));
        self.push(enc_str_uoff(X19, X20, 16));
        self.push(enc_mov_reg(X0, X20));
        self.epilogue(32, 1);
        start
    }

    // List cells are [head, tail]. Append one word per cell, retaining
    // order without a separate length traversal or temporary list.
    fn emit_array_from_list(&mut self, new: u32, push_word: u32) -> u32 {
        let start = self.align16();
        self.prologue(32, 1);
        self.push(enc_mov_reg(X19, X0));
        self.push(enc_movz(X0, 0, 0));
        self.bl_local(new);
        let empty = self.words.len();
        self.push(enc_cbz(X19, 0));
        let next = self.words.len();
        self.push(enc_ldr_uoff(X1, X19, 0));
        self.push(enc_ldr_uoff(X19, X19, 8));
        self.bl_local(push_word);
        self.push(enc_cbnz(X19, next as i32 - self.words.len() as i32));
        self.words[empty] = enc_cbz(X19, (self.words.len() - empty) as i32);
        self.epilogue(32, 1);
        start
    }

    fn emit_buf_push_scalar(&mut self, bytes: u32, big_endian: bool) -> u32 {
        let start = self.align16();
        self.prologue(32, 1);
        self.push(enc_mov_reg(X19, X0)); // buf
        self.push(enc_mov_reg(X20, X1)); // val
        self.push(enc_movz(X1, bytes as u16, 0));
        self.bl_local(self.ensure_off);
        self.push(enc_ldr_uoff(X9, X19, 0));  // data
        self.push(enc_ldr_uoff(X10, X19, 8)); // len
        match (bytes, big_endian) {
            (1, _) => self.push(enc_strb_reg(X20, X9, X10)),
            (2, _) => self.push(enc_strh_reg(X20, X9, X10)),
            (4, false) => self.push(enc_str_w_reg(X20, X9, X10)),
            (4, true) => {
                self.push(enc_rev32(X11, X20));
                self.push(enc_str_w_reg(X11, X9, X10));
            }
            (8, false) => self.push(enc_str_x_reg(X20, X9, X10)),
            (8, true) => {
                self.push(enc_rev64(X11, X20));
                self.push(enc_str_x_reg(X11, X9, X10));
            }
            _ => {}
        }
        self.push(enc_add_imm(X10, X10, bytes));
        self.push(enc_str_uoff(X10, X19, 8));
        self.push(enc_mov_reg(X0, X19));
        self.epilogue(32, 1);
        start
    }

    fn emit_buf_push_zeros(&mut self) -> u32 {
        // (x0 = buf, x1 = count) -> buf
        let start = self.align16();
        self.prologue(32, 1);
        self.push(enc_mov_reg(X19, X0));
        self.push(enc_mov_reg(X20, X1));
        let br_zero = self.words.len();
        self.push(enc_cbz(X20, 0));
        self.bl_local(self.ensure_off);
        self.push(enc_ldr_uoff(X9, X19, 0));
        self.push(enc_ldr_uoff(X10, X19, 8));
        self.push(enc_add_reg(X0, X9, X10));
        self.push(enc_movz(X1, 0, 0));
        self.push(enc_mov_reg(X2, X20));
        self.bl_extern("memset");
        self.push(enc_ldr_uoff(X10, X19, 8));
        self.push(enc_add_reg(X10, X10, X20));
        self.push(enc_str_uoff(X10, X19, 8));
        let done = self.words.len();
        self.words[br_zero] = enc_cbz(X20, (done as i64 - br_zero as i64) as i32);
        self.push(enc_mov_reg(X0, X19));
        self.epilogue(32, 1);
        start
    }

    fn emit_buf_compare(&mut self) -> u32 {
        let start = self.align16();
        self.prologue(32, 1);
        self.push(enc_ldr_uoff(X19, X0, 8));
        self.push(enc_ldr_uoff(X20, X1, 8));
        self.push(enc_mov_reg(X2, X19));
        self.push(enc_cmp_reg(X19, X20));
        self.push(enc_b_cond(COND_LO, 2));
        self.push(enc_mov_reg(X2, X20));
        let empty = self.words.len();
        self.push(enc_cbz(X2, 0));
        self.push(enc_ldr_uoff(X0, X0, 0));
        self.push(enc_ldr_uoff(X1, X1, 0));
        self.bl_extern("memcmp");
        // memcmp returns a signed C int. Compare W0, ignoring the upper word.
        self.push(enc_cmp_imm(X0, 0) & !(1 << 31));
        self.push(enc_b_cond(COND_NE, 2));
        self.words[empty] = enc_cbz(X2, (self.words.len() - empty) as i32);
        self.push(enc_cmp_reg(X19, X20));
        self.push(enc_cset(X0, COND_GT));
        self.push(enc_cset(X9, COND_LT));
        self.push(enc_sub_reg(X0, X0, X9));
        self.epilogue(32, 1);
        start
    }

    fn emit_memmove(&mut self) -> u32 {
        let start = self.align16();
        self.prologue(16, 0);
        self.bl_extern("memmove");
        self.epilogue(16, 0);
        start
    }

    fn emit_buf_push_buf(&mut self) -> u32 {
        // (x0 = dst, x1 = src, x2 = off, x3 = len) -> dst
        let start = self.align16();
        self.prologue(48, 2);
        self.push(enc_mov_reg(X19, X0)); // dst
        self.push(enc_mov_reg(X20, X1)); // src
        self.push(enc_mov_reg(X21, X2)); // off
        self.push(enc_mov_reg(X22, X3)); // len
        let br_zero = self.words.len();
        self.push(enc_cbz(X22, 0));
        self.push(enc_mov_reg(X1, X22));
        self.bl_local(self.ensure_off);
        self.push(enc_ldr_uoff(X9, X19, 0));
        self.push(enc_ldr_uoff(X10, X19, 8));
        self.push(enc_add_reg(X0, X9, X10));  // dst_ptr + dst_len
        self.push(enc_ldr_uoff(X11, X20, 0));
        self.push(enc_add_reg(X1, X11, X21)); // src_ptr + off
        self.push(enc_mov_reg(X2, X22));
        self.bl_extern("memcpy");
        self.push(enc_ldr_uoff(X10, X19, 8));
        self.push(enc_add_reg(X10, X10, X22));
        self.push(enc_str_uoff(X10, X19, 8));
        let done = self.words.len();
        self.words[br_zero] = enc_cbz(X22, (done as i64 - br_zero as i64) as i32);
        self.push(enc_mov_reg(X0, X19));
        self.epilogue(48, 2);
        start
    }

    fn emit_buf_push_str(&mut self) -> u32 {
        // (x0 = dst, x1 = rodata_str `[len: u64, bytes...]`) -> dst
        let start = self.align16();
        self.prologue(48, 2);
        self.push(enc_mov_reg(X19, X0));
        self.push(enc_mov_reg(X20, X1));
        self.push(enc_ldr_uoff(X21, X20, 0)); // str len
        let br_zero = self.words.len();
        self.push(enc_cbz(X21, 0));
        self.push(enc_mov_reg(X1, X21));
        self.bl_local(self.ensure_off);
        self.push(enc_ldr_uoff(X9, X19, 0));
        self.push(enc_ldr_uoff(X10, X19, 8));
        self.push(enc_add_reg(X0, X9, X10));
        self.push(enc_add_imm(X1, X20, 8));
        self.push(enc_mov_reg(X2, X21));
        self.bl_extern("memcpy");
        self.push(enc_ldr_uoff(X10, X19, 8));
        self.push(enc_add_reg(X10, X10, X21));
        self.push(enc_str_uoff(X10, X19, 8));
        let done = self.words.len();
        self.words[br_zero] = enc_cbz(X21, (done as i64 - br_zero as i64) as i32);
        self.push(enc_mov_reg(X0, X19));
        self.epilogue(48, 2);
        start
    }

    fn emit_buf_set_len(&mut self) -> u32 {
        let start = self.align16();
        self.push(enc_str_uoff(X1, X0, 8));
        self.push(enc_ret());
        start
    }

    fn emit_buf_resize_zero(&mut self) -> u32 {
        // (x0 = buf, x1 = new_len) -> buf (ensures capacity, zeroes entire buffer, sets len = new_len)
        let start = self.align16();
        self.prologue(32, 1);
        self.push(enc_mov_reg(X19, X0));
        self.push(enc_mov_reg(X20, X1));
        self.push(enc_str_uoff(XZR, X19, 8)); // len = 0
        self.push(enc_mov_reg(X1, X20));
        self.bl_local(self.ensure_off);
        let br_z = self.words.len();
        self.push(enc_cbz(X20, 0));
        self.push(enc_ldr_uoff(X0, X19, 0));
        self.push(enc_movz(X1, 0, 0));
        self.push(enc_mov_reg(X2, X20));
        self.bl_extern("memset");
        let done = self.words.len();
        self.words[br_z] = enc_cbz(X20, (done as i64 - br_z as i64) as i32);
        self.push(enc_str_uoff(X20, X19, 8));
        self.push(enc_mov_reg(X0, X19));
        self.epilogue(32, 1);
        start
    }

    fn emit_buf_free(&mut self) -> u32 {
        let start = self.align16();
        self.prologue(32, 1);
        self.push(enc_mov_reg(X19, X0));
        let br_null = self.words.len();
        self.push(enc_cbz(X19, 0));
        self.push(enc_ldr_uoff(X9, X19, 16)); // cap
        let br_ro = self.words.len();
        self.push(enc_cbz(X9, 0));
        self.push(enc_ldr_uoff(X0, X19, 0));
        self.bl_extern("free");
        let after_d = self.words.len();
        self.words[br_ro] = enc_cbz(X9, (after_d as i64 - br_ro as i64) as i32);
        self.push(enc_mov_reg(X0, X19));
        self.bl_extern("free");
        let done = self.words.len();
        self.words[br_null] = enc_cbz(X19, (done as i64 - br_null as i64) as i32);
        self.push(enc_movz(X0, 0, 0));
        self.epilogue(32, 1);
        start
    }

    fn emit_buf_eq(&mut self, literal_a: bool, literal_b: bool) -> u32 {
        // Buffers hold [data, len, cap], literals hold [len, bytes...].
        let start = self.align16();
        self.push(enc_ldr_uoff(X9, X0, if literal_a { 0 } else { 8 }));
        self.push(enc_ldr_uoff(X10, X1, if literal_b { 0 } else { 8 }));
        self.push(enc_cmp_reg(X9, X10));
        self.push(enc_b_cond(COND_EQ, 3));
        self.push(enc_movz(X0, 0, 0));
        self.push(enc_ret());
        self.prologue(16, 0);
        self.push(if literal_a { enc_add_imm(X0, X0, 8) } else { enc_ldr_uoff(X0, X0, 0) });
        self.push(if literal_b { enc_add_imm(X1, X1, 8) } else { enc_ldr_uoff(X1, X1, 0) });
        self.push(enc_mov_reg(X2, X9));
        self.bl_extern("memcmp");
        self.push(enc_cmp_imm(X0, 0));
        self.push(enc_cset(X0, COND_EQ));
        self.epilogue(16, 0);
        start
    }

    fn emit_buf_slice_eq(&mut self) -> u32 {
        // (x0 = a, x1 = off, x2 = len, x3 = b) -> 0/1
        let start = self.align16();
        self.push(enc_ldr_uoff(X9, X3, 8));
        self.push(enc_cmp_reg(X2, X9));
        self.push(enc_b_cond(COND_EQ, 3));
        self.push(enc_movz(X0, 0, 0));
        self.push(enc_ret());
        self.prologue(16, 0);
        self.push(enc_ldr_uoff(X10, X0, 0));
        self.push(enc_add_reg(X0, X10, X1));
        self.push(enc_ldr_uoff(X1, X3, 0));
        // x2 already holds len
        self.bl_extern("memcmp");
        self.push(enc_cmp_imm(X0, 0));
        self.push(enc_cset(X0, COND_EQ));
        self.epilogue(16, 0);
        start
    }

    fn emit_buf_fnv1a(&mut self) -> u32 {
        // (x0 = buf, x1 = off, x2 = len) -> u64 FNV-1a hash (leaf, zero calls!)
        let start = self.align16();
        self.push(enc_ldr_uoff(X9, X0, 0));
        self.push(enc_add_reg(X9, X9, X1)); // ptr = data + off
        emit_imm64(&mut self.words, X0, 0xcbf2_9ce4_8422_2325u64 as i64);
        emit_imm64(&mut self.words, X10, 0x0000_0100_0000_01b3u64 as i64);
        self.push(enc_movz(X11, 0, 0));
        let lp = self.words.len() as i64;
        self.push(enc_cmp_reg(X11, X2));
        self.push(enc_b_cond(COND_HS, 6));
        self.push(enc_ldrb_reg(X12, X9, X11));
        self.push(enc_eor_reg(X0, X0, X12));
        self.push(enc_mul(X0, X0, X10));
        self.push(enc_add_imm(X11, X11, 1));
        self.push(enc_b((lp - self.words.len() as i64) as i32));
        self.push(enc_ret());
        start
    }

    // Immutable views use zero capacity, as for constant byte strings.
    fn byte_view(&mut self) {
        self.push(enc_movz(X0, 24, 0));
        self.bl_extern("malloc");
        self.push(enc_str_uoff(X19, X0, 0));
        self.push(enc_str_uoff(X20, X0, 8));
        self.push(enc_str_uoff(XZR, X0, 16));
    }

    fn emit_str_to_buf(&mut self) -> u32 {
        let start = self.align16();
        self.prologue(32, 1);
        self.push(enc_add_imm(X19, X0, 8));
        self.push(enc_ldr_uoff(X20, X0, 0));
        self.byte_view();
        self.epilogue(32, 1);
        start
    }

    fn emit_map_package(&mut self) -> u32 {
        let start = self.align16();
        self.prologue(32, 1);
        self.push(enc_mov_reg(X20, X1));
        self.push(enc_mov_reg(X4, X0)); // fd
        self.push(enc_movz(X0, 0, 0));
        self.push(enc_movz(X2, 1, 0)); // PROT_READ
        self.push(enc_movz(X3, 2, 0)); // MAP_PRIVATE
        self.push(enc_movz(5, 0, 0)); // offset
        self.bl_extern("mmap");
        self.push(enc_mov_reg(X19, X0));
        self.push(enc_add_imm(X9, X0, 1)); // MAP_FAILED == -1
        let failed = self.words.len();
        self.push(enc_cbz(X9, 0));
        self.byte_view();
        self.epilogue(32, 1);
        self.words[failed] = enc_cbz(X9, (self.words.len() - failed) as i32);
        self.bl_extern("__error");
        self.push(enc_ldr_w_uoff(X0, X0, 0));
        self.push(enc_sub_reg(X0, XZR, X0));
        self.epilogue(32, 1);
        start
    }

    fn emit_cli_argc(&mut self) -> u32 {
        let start = self.align16();
        self.adrp_data(X9, DATA_OFF_ARGC);
        self.push(enc_ldr_uoff(X0, X9, 0));
        self.push(enc_ret());
        start
    }

    fn emit_cli_argv(&mut self) -> u32 {
        // (x0 = idx) -> ByteBuf { data = argv[idx], len = strlen(argv[idx]), cap = 0 }
        let start = self.align16();
        self.prologue(32, 1);
        self.adrp_data(X9, DATA_OFF_ARGC);
        self.push(enc_ldr_uoff(X10, X9, 0)); // argc
        self.push(enc_cmp_reg(X0, X10));
        let br_oob = self.words.len();
        self.push(enc_b_cond(COND_HS, 0));
        self.adrp_data(X9, DATA_OFF_ARGV);
        self.push(enc_ldr_uoff(X10, X9, 0)); // argv
        self.push(enc_movz(X11, 3, 0));
        self.push(enc_lslv(X12, X0, X11));   // idx * 8
        self.push(enc_ldr_x_reg(X19, X10, X12)); // cstr = argv[idx]
        self.push(enc_mov_reg(X0, X19));
        self.bl_extern("strlen");
        self.push(enc_mov_reg(X20, X0)); // len
        self.push(enc_movz(X0, 24, 0));
        self.bl_extern("malloc");
        self.push(enc_str_uoff(X19, X0, 0));
        self.push(enc_str_uoff(X20, X0, 8));
        self.push(enc_str_uoff(XZR, X0, 16));
        self.epilogue(32, 1);

        let oob = self.words.len();
        self.words[br_oob] = enc_b_cond(COND_HS, (oob as i64 - br_oob as i64) as i32);
        self.push(enc_movz(X0, 0, 0));
        self.epilogue(32, 1);
        start
    }

    // x19 is the descriptor, x20 the requested length. Leave the
    // descriptor open and the counted result in x22, including short reads.
    fn read_buffer(&mut self) {
        // Allocate ByteBuf of cap = limit + 1
        self.push(enc_add_imm(X21, X20, 1));
        self.push(enc_cmp_imm(X21, 64));
        self.push(enc_b_cond(COND_HS, 2));
        self.push(enc_movz(X21, 64, 0));
        self.push(enc_movz(X0, 24, 0));
        self.bl_extern("malloc");
        self.push(enc_mov_reg(X22, X0)); // buf
        self.push(enc_mov_reg(X0, X21));
        self.bl_extern("malloc");
        self.push(enc_mov_reg(X23, X0)); // data
        self.push(enc_str_uoff(X23, X22, 0));
        self.push(enc_str_uoff(X20, X22, 8));
        self.push(enc_str_uoff(X21, X22, 16));

        // Read loop: x24 = got = 0; while got < limit { n = read(fd, data + got, limit - got); if n <= 0 break; got += n }
        self.push(enc_movz(X24, 0, 0));
        let lp = self.words.len() as i64;
        self.push(enc_cmp_reg(X24, X20));
        let br_done_rd = self.words.len();
        self.push(enc_b_cond(COND_HS, 0));
        self.push(enc_mov_reg(X0, X19));
        self.push(enc_add_reg(X1, X23, X24));
        self.push(enc_sub_reg(X2, X20, X24));
        self.bl_extern("read");
        self.push(enc_cmp_imm(X0, 0));
        let br_eof = self.words.len();
        self.push(enc_b_cond(COND_LE, 0));
        self.push(enc_add_reg(X24, X24, X0));
        self.push(enc_b((lp - self.words.len() as i64) as i32));

        let done_rd = self.words.len();
        self.words[br_done_rd] = enc_b_cond(COND_HS, (done_rd as i64 - br_done_rd as i64) as i32);
        self.words[br_eof] = enc_b_cond(COND_LE, (done_rd as i64 - br_eof as i64) as i32);
        self.push(enc_str_uoff(X24, X22, 8));
        self.push(enc_strb_reg(XZR, X23, X24)); // NUL terminate
    }

    fn emit_io_read(&mut self) -> u32 {
        let start = self.align16();
        self.prologue(64, 3);
        self.push(enc_mov_reg(X20, X0));
        self.push(enc_movz(X19, 0, 0));
        self.read_buffer();
        self.push(enc_mov_reg(X0, X22));
        self.epilogue(64, 3);
        start
    }

    fn emit_fs_read_file(&mut self) -> u32 {
        // (x0 = path_buf) -> ByteBuf (or 0 on open failure)
        // Frame: [0..16] fp/lr, [16..64] x19..x24, [64..208] struct stat (144 B), [208..1232] cpath (1024 B)
        let frame: i32 = 1232;
        let start = self.align16();
        self.prologue(frame, 3);
        self.push(enc_add_imm(X1, SP, 208)); // cpath
        self.push(enc_movz(X2, 1024, 0));
        self.bl_local(self.cstr_copy_off);
        // fd = open(cpath, O_RDONLY=0, 0)
        self.push(enc_add_imm(X0, SP, 208));
        self.push(enc_movz(X1, 0, 0));
        self.push(enc_movz(X2, 0, 0));
        self.bl_extern("open");
        self.push(enc_mov_reg(X19, X0)); // fd
        self.push(enc_cmp_imm(X19, 0));
        let br_err = self.words.len();
        self.push(enc_b_cond(COND_LT, 0));

        // fstat(fd, &st) -> st_size at [SP + 64 + 96] = [SP + 160]
        self.push(enc_mov_reg(X0, X19));
        self.push(enc_add_imm(X1, SP, 64));
        self.bl_extern("fstat");
        self.push(enc_ldr_uoff(X20, SP, 160)); // file_size
        self.read_buffer();
        self.push(enc_mov_reg(X0, X19));
        self.bl_extern("close");
        self.push(enc_mov_reg(X0, X22));
        self.epilogue(frame, 3);

        let err_pos = self.words.len();
        self.words[br_err] = enc_b_cond(COND_LT, (err_pos as i64 - br_err as i64) as i32);
        self.push(enc_movz(X0, 0, 0));
        self.epilogue(frame, 3);
        start
    }

    fn emit_fs_write(&mut self, make_exec: bool) -> u32 {
        // (x0 = path_buf, x1 = data_buf) -> 0 on success, -1 on error
        // Frame: [0..16] variadic arg slot for open()! Wait: keep [0..16] for fp/lr,
        // allocate extra 16B before open() call for variadic `mode` at [sp, #0]!
        // Layout: [0..16] fp/lr, [16..64] x19..x24, [64..1088] path (1024B), [1088..2112] tmp_path (1024B)
        let frame: i32 = 2112;
        let start = self.align16();
        self.prologue(frame, 3);
        self.push(enc_mov_reg(X19, X1)); // data_buf
        self.push(enc_add_imm(X1, SP, 64));
        self.push(enc_movz(X2, 1024, 0));
        self.bl_local(self.cstr_copy_off);
        self.push(enc_mov_reg(X24, X0)); // path_len

        if make_exec {
            // Copy path to tmp_path = [SP + 1088] and append ".tmp\0" (fresh inode -> clean arm64 codesig!)
            self.push(enc_add_imm(X0, SP, 1088));
            self.push(enc_add_imm(X1, SP, 64));
            self.push(enc_mov_reg(X2, X24));
            self.bl_extern("memcpy");
            self.push(enc_add_imm(X9, SP, 1088));
            self.push(enc_add_reg(X9, X9, X24));
            self.push(enc_movz(X10, b'.' as u16, 0));
            self.push(enc_strb_uoff(X10, X9, 0));
            self.push(enc_movz(X10, b't' as u16, 0));
            self.push(enc_strb_uoff(X10, X9, 1));
            self.push(enc_movz(X10, b'm' as u16, 0));
            self.push(enc_strb_uoff(X10, X9, 2));
            self.push(enc_movz(X10, b'p' as u16, 0));
            self.push(enc_strb_uoff(X10, X9, 3));
            self.push(enc_strb_uoff(XZR, X9, 4));
        }

        // open(target_path, O_WRONLY|O_CREAT|O_TRUNC = 0x601, mode = 0o755 or 0o644)
        // On Darwin ARM64, variadic `mode` MUST be at [sp, #0]!
        let mode: u16 = if make_exec { 0o755 } else { 0o644 };
        self.push(enc_sub_imm(SP, SP, 16));
        self.push(enc_movz(X2, mode, 0));
        self.push(enc_str_uoff(X2, SP, 0));
        let path_off_from_sp = if make_exec { 1088 + 16 } else { 64 + 16 };
        self.push(enc_add_imm(X0, SP, path_off_from_sp));
        self.push(enc_movz(X1, 0x0601, 0));
        self.bl_extern("open");
        self.push(enc_add_imm(SP, SP, 16));
        self.push(enc_mov_reg(X20, X0)); // fd
        self.push(enc_cmp_imm(X20, 0));
        let br_err = self.words.len();
        self.push(enc_b_cond(COND_LT, 0));

        let br_wr_err = self.write_all();
        self.push(enc_mov_reg(X0, X20));
        self.bl_extern("close");
        if make_exec {
            self.push(enc_add_imm(X0, SP, 1088));
            self.push(enc_movz(X1, 0o755, 0));
            self.bl_extern("chmod");
            self.push(enc_add_imm(X0, SP, 1088));
            self.push(enc_add_imm(X1, SP, 64));
            self.bl_extern("rename");
        }
        self.push(enc_movz(X0, 0, 0));
        self.epilogue(frame, 3);

        let wr_err = self.words.len();
        self.words[br_wr_err] = enc_b_cond(COND_LE, (wr_err as i64 - br_wr_err as i64) as i32);
        self.push(enc_mov_reg(X0, X20));
        self.bl_extern("close");

        let err_pos = self.words.len();
        self.words[br_err] = enc_b_cond(COND_LT, (err_pos as i64 - br_err as i64) as i32);
        emit_imm64(&mut self.words, X0, -1);
        self.epilogue(frame, 3);
        start
    }

    // X19 holds the buffer, X20 the descriptor. Return the failure branch
    // so the caller can clean up an owned file or trap on a failed ioWrite.
    fn write_all(&mut self) -> usize {
        // Write loop
        self.push(enc_ldr_uoff(X21, X19, 0)); // data ptr
        self.push(enc_ldr_uoff(X22, X19, 8)); // total len
        self.push(enc_movz(X23, 0, 0));       // sent = 0
        let lp = self.words.len() as i64;
        self.push(enc_cmp_reg(X23, X22));
        let br_done_wr = self.words.len();
        self.push(enc_b_cond(COND_HS, 0));
        self.push(enc_mov_reg(X0, X20));
        self.push(enc_add_reg(X1, X21, X23));
        self.push(enc_sub_reg(X2, X22, X23));
        self.bl_extern("write");
        self.push(enc_cmp_imm(X0, 0));
        let br_wr_err = self.words.len();
        self.push(enc_b_cond(COND_LE, 0));
        self.push(enc_add_reg(X23, X23, X0));
        self.push(enc_b((lp - self.words.len() as i64) as i32));

        let done_wr = self.words.len();
        self.words[br_done_wr] = enc_b_cond(COND_HS, (done_wr as i64 - br_done_wr as i64) as i32);
        br_wr_err
    }

    fn emit_io_write(&mut self) -> u32 {
        let start = self.align16();
        self.prologue(64, 3);
        self.push(enc_mov_reg(X19, X0));
        self.push(enc_movz(X20, 1, 0));
        let failed = self.write_all();
        self.push(enc_movz(X0, 0, 0));
        self.epilogue(64, 3);
        self.words[failed] = enc_b_cond(COND_LE, (self.words.len() - failed) as i32);
        self.push(0xd420_0000); // brk #0
        start
    }

    fn emit_io_print_buf(&mut self, fd: u16) -> u32 {
        let start = self.align16();
        self.prologue(16, 0);
        self.push(enc_ldr_uoff(X1, X0, 0));
        self.push(enc_ldr_uoff(X2, X0, 8));
        self.push(enc_movz(X0, fd, 0));
        self.bl_extern("write");
        self.epilogue(16, 0);
        start
    }

    fn emit_io_print_int(&mut self) -> u32 {
        // Format signed i64 in x0 + '\n' into [SP + 16 .. SP + 48] and write(1, ptr, len)
        let start = self.align16();
        self.prologue(64, 0);
        self.push(enc_add_imm(X9, SP, 48)); // cursor at end
        self.push(enc_sub_imm(X9, X9, 1));
        self.push(enc_movz(X10, b'\n' as u16, 0));
        self.push(enc_strb_uoff(X10, X9, 0));
        self.push(enc_movz(X11, 0, 0)); // is_neg = 0
        self.push(enc_cmp_imm(X0, 0));
        self.push(enc_b_cond(COND_GE, 3));
        self.push(enc_sub_reg(X0, XZR, X0));
        self.push(enc_movz(X11, 1, 0));
        self.push(enc_movz(X12, 10, 0));
        let lp = self.words.len() as i64;
        self.push(enc_udiv(X1, X0, X12));
        self.push(enc_msub(X2, X1, X12, X0)); // rem
        self.push(enc_add_imm(X2, X2, b'0' as u32));
        self.push(enc_sub_imm(X9, X9, 1));
        self.push(enc_strb_uoff(X2, X9, 0));
        self.push(enc_mov_reg(X0, X1));
        self.push(enc_cbnz(X0, (lp - self.words.len() as i64) as i32));
        self.push(enc_cbz(X11, 4));
        self.push(enc_movz(X10, b'-' as u16, 0));
        self.push(enc_sub_imm(X9, X9, 1));
        self.push(enc_strb_uoff(X10, X9, 0));
        self.push(enc_mov_reg(X1, X9));
        self.push(enc_add_imm(X2, SP, 48));
        self.push(enc_sub_reg(X2, X2, X9));
        self.push(enc_movz(X0, 1, 0));
        self.bl_extern("write");
        self.epilogue(64, 0);
        start
    }

    fn emit_sha256_page(&mut self) -> u32 {
        // (x0 = src_buf, x1 = off, x2 = len, x3 = dst_buf, x4 = dst_off) -> 0
        // Calls Apple Silicon hardware `CC_SHA256(src_data + off, (u32)len, dst_data + dst_off)`!
        let start = self.align16();
        self.prologue(16, 0);
        self.push(enc_ldr_uoff(X9, X0, 0));
        self.push(enc_add_reg(X0, X9, X1));
        self.push(enc_mov_reg(X1, X2));
        self.push(enc_ldr_uoff(X10, X3, 0));
        self.push(enc_add_reg(X2, X10, X4));
        self.bl_extern("CC_SHA256");
        self.push(enc_movz(X0, 0, 0));
        self.epilogue(16, 0);
        start
    }

    fn emit_time_now_ns(&mut self) -> u32 {
        // clock_gettime(CLOCK_MONOTONIC=6, &ts) -> tv_sec * 1e9 + tv_nsec
        let start = self.align16();
        self.prologue(32, 0);
        self.push(enc_movz(X0, 6, 0));
        self.push(enc_add_imm(X1, SP, 16));
        self.bl_extern("clock_gettime");
        self.push(enc_ldr_uoff(X9, SP, 16));  // tv_sec
        self.push(enc_ldr_uoff(X10, SP, 24)); // tv_nsec
        emit_imm64(&mut self.words, X11, 1_000_000_000);
        self.push(enc_mul(X0, X9, X11));
        self.push(enc_add_reg(X0, X0, X10));
        self.epilogue(32, 0);
        start
    }

    fn emit_par_for(&mut self) -> u32 {
        // (x0 = n_threads (clamped 1..32), x1 = fn_ptr(arg_struct), x2 = ctx_ptr) -> 0
        // Each thread receives a 24-byte struct `[tid, n_threads, ctx_ptr]` on stack!
        // Frame: [0..16] fp/lr, [16..64] x19..x24, [64..320] pthread_t[32] (256B), [320..1088] args[32]*24 (768B)
        let frame: i32 = 1088;
        let start = self.align16();
        self.prologue(frame, 3);
        self.push(enc_mov_reg(X19, X0)); // n_threads
        self.push(enc_cmp_imm(X19, 1));
        self.push(enc_b_cond(COND_HS, 2));
        self.push(enc_movz(X19, 1, 0));
        self.push(enc_cmp_imm(X19, 32));
        self.push(enc_b_cond(COND_LS, 2));
        self.push(enc_movz(X19, 32, 0));
        self.push(enc_mov_reg(X20, X1)); // fn_ptr
        self.push(enc_mov_reg(X21, X2)); // ctx_ptr

        // Spawn threads 0..n_threads-1
        self.push(enc_movz(X22, 0, 0));
        let sp_lp = self.words.len() as i64;
        self.push(enc_cmp_reg(X22, X19));
        let br_join = self.words.len();
        self.push(enc_b_cond(COND_HS, 0));
        // arg_ptr = SP + 320 + tid * 24
        self.push(enc_movz(X9, 24, 0));
        self.push(enc_mul(X10, X22, X9));
        self.push(enc_add_imm(X3, SP, 320));
        self.push(enc_add_reg(X3, X3, X10));
        self.push(enc_str_uoff(X22, X3, 0)); // tid
        self.push(enc_str_uoff(X19, X3, 8)); // n_threads
        self.push(enc_str_uoff(X21, X3, 16)); // ctx
        // pthread_create(&tids[tid], NULL, fn_ptr, arg_ptr)
        self.push(enc_movz(X9, 3, 0));
        self.push(enc_lslv(X10, X22, X9));
        self.push(enc_add_imm(X0, SP, 64));
        self.push(enc_add_reg(X0, X0, X10));
        self.push(enc_movz(X1, 0, 0));
        self.push(enc_mov_reg(X2, X20));
        self.bl_extern("pthread_create");
        self.push(enc_add_imm(X22, X22, 1));
        self.push(enc_b((sp_lp - self.words.len() as i64) as i32));

        // Join threads 0..n_threads-1
        let join_pos = self.words.len();
        self.words[br_join] = enc_b_cond(COND_HS, (join_pos as i64 - br_join as i64) as i32);
        self.push(enc_movz(X22, 0, 0));
        let j_lp = self.words.len() as i64;
        self.push(enc_cmp_reg(X22, X19));
        let br_done = self.words.len();
        self.push(enc_b_cond(COND_HS, 0));
        self.push(enc_movz(X9, 3, 0));
        self.push(enc_lslv(X10, X22, X9));
        self.push(enc_add_imm(X11, SP, 64));
        self.push(enc_ldr_x_reg(X0, X11, X10));
        self.push(enc_movz(X1, 0, 0));
        self.bl_extern("pthread_join");
        self.push(enc_add_imm(X22, X22, 1));
        self.push(enc_b((j_lp - self.words.len() as i64) as i32));

        let done_pos = self.words.len();
        self.words[br_done] = enc_b_cond(COND_HS, (done_pos as i64 - br_done as i64) as i32);
        self.push(enc_movz(X0, 0, 0));
        self.epilogue(frame, 3);
        start
    }

    fn emit_sys_exit(&mut self) -> u32 {
        let start = self.align16();
        self.bl_extern("exit");
        self.push(enc_ret());
        start
    }
}

/// Emit the complete self-contained AArch64 runtime library into a contiguous word slab,
/// registering all required `/usr/lib/libSystem.B.dylib` symbols in `imports`.
pub fn emit_aarch64_runtime(imports: &mut DynamicImportTable, arenas: bool) -> EmittedRuntime {
    let mut asm = RtAsm::new(imports);
    asm.ensure_off = asm.emit_buf_ensure();
    asm.cstr_copy_off = asm.emit_copy_cstr();

    let mut rt_offsets = [u32::MAX; RT_COUNT];
    if arenas {
        asm.scoped_alloc = Some(asm.emit_scoped_alloc());
        rt_offsets[RT_ARENA_NEW as usize] = asm.emit_enter_arena(false);
        rt_offsets[RT_ARENA_PHASE as usize] = asm.emit_enter_arena(true);
        rt_offsets[RT_ARENA_LEAVE as usize] = asm.emit_leave_arena();
    }
    rt_offsets[RT_ALLOC_CTOR as usize] = asm.emit_alloc_ctor();
    rt_offsets[RT_ALLOC_CLOSURE as usize] = asm.emit_alloc_closure();
    rt_offsets[RT_RC_DUP as usize] = asm.emit_rc_dup();
    rt_offsets[RT_RC_DROP as usize] = asm.emit_rc_drop();
    rt_offsets[RT_BUF_NEW as usize] = asm.emit_buf_new();
    rt_offsets[RT_BUF_PUSH_U8 as usize] = asm.emit_buf_push_scalar(1, false);
    rt_offsets[RT_BUF_PUSH_U16 as usize] = asm.emit_buf_push_scalar(2, false);
    rt_offsets[RT_BUF_PUSH_U32 as usize] = asm.emit_buf_push_scalar(4, false);
    rt_offsets[RT_BUF_PUSH_U64 as usize] = asm.emit_buf_push_scalar(8, false);
    rt_offsets[RT_ARRAY_FROM_LIST as usize] = asm.emit_array_from_list(
        rt_offsets[RT_BUF_NEW as usize], rt_offsets[RT_BUF_PUSH_U64 as usize],
    );
    rt_offsets[RT_BUF_PUSH_U32_BE as usize] = asm.emit_buf_push_scalar(4, true);
    rt_offsets[RT_BUF_PUSH_U64_BE as usize] = asm.emit_buf_push_scalar(8, true);
    rt_offsets[RT_BUF_PUSH_ZEROS as usize] = asm.emit_buf_push_zeros();
    rt_offsets[RT_MEMMOVE as usize] = asm.emit_memmove();
    rt_offsets[RT_BUF_PUSH_BUF as usize] = asm.emit_buf_push_buf();
    rt_offsets[RT_BUF_PUSH_STR as usize] = asm.emit_buf_push_str();
    rt_offsets[RT_BUF_SET_LEN as usize] = asm.emit_buf_set_len();
    rt_offsets[RT_BUF_RESIZE_ZERO as usize] = asm.emit_buf_resize_zero();
    rt_offsets[RT_BUF_FREE as usize] = asm.emit_buf_free();
    rt_offsets[RT_BUF_COMPARE as usize] = asm.emit_buf_compare();
    rt_offsets[RT_BUF_EQ as usize] = asm.emit_buf_eq(false, false);
    rt_offsets[RT_BUF_LITERAL_EQ as usize] = asm.emit_buf_eq(false, true);
    rt_offsets[RT_LITERAL_EQ as usize] = asm.emit_buf_eq(true, true);
    rt_offsets[RT_BUF_SLICE_EQ as usize] = asm.emit_buf_slice_eq();
    rt_offsets[RT_BUF_FNV1A as usize] = asm.emit_buf_fnv1a();
    rt_offsets[RT_STR_TO_BUF as usize] = asm.emit_str_to_buf();
    rt_offsets[RT_CLI_ARGC as usize] = asm.emit_cli_argc();
    rt_offsets[RT_CLI_ARGV as usize] = asm.emit_cli_argv();
    rt_offsets[RT_FS_READ_FILE as usize] = asm.emit_fs_read_file();
    rt_offsets[RT_FS_WRITE_FILE as usize] = asm.emit_fs_write(false);
    rt_offsets[RT_FS_WRITE_EXEC as usize] = asm.emit_fs_write(true);
    rt_offsets[RT_MAP_PACKAGE as usize] = asm.emit_map_package();
    rt_offsets[RT_IO_READ as usize] = asm.emit_io_read();
    rt_offsets[RT_RANDOM_BYTES as usize] = asm.emit_random_bytes(rt_offsets[RT_BUF_NEW as usize]);
    rt_offsets[RT_FS_MKDIR as usize] = asm.emit_path_operation(true);
    rt_offsets[RT_FS_REMOVE as usize] = asm.emit_path_operation(false);
    rt_offsets[RT_IO_WRITE as usize] = asm.emit_io_write();
    rt_offsets[RT_IO_PRINT_BUF as usize] = asm.emit_io_print_buf(1);
    rt_offsets[RT_IO_EPRINT_BUF as usize] = asm.emit_io_print_buf(2);
    rt_offsets[RT_IO_PRINT_INT as usize] = asm.emit_io_print_int();
    rt_offsets[RT_SHA256_PAGE as usize] = asm.emit_sha256_page();
    rt_offsets[RT_TIME_NOW_NS as usize] = asm.emit_time_now_ns();
    rt_offsets[RT_PAR_FOR as usize] = asm.emit_par_for();
    rt_offsets[RT_SYS_EXIT as usize] = asm.emit_sys_exit();
    asm.align16();

    EmittedRuntime {
        words: asm.words,
        relocs: asm.relocs,
        rt_offsets,
    }
}
