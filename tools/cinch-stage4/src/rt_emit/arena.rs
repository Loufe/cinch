//! Per-thread scoped blocks for the standalone Darwin runtime. Only
//! constructors and closures enter a scope. Bytes keep their own storage.
use super::*;

const PARENT: u32 = 0;
const CHUNK: u32 = 8;
const CURSOR: u32 = 16;
const END: u32 = 24;
const NEXT_SIZE: u32 = 32;
const MIN_CHUNK: i64 = 64 << 10;
const MAX_CHUNK: i64 = 64 << 20;
const TRAP: u32 = 0xd420_0000;

impl RtAsm<'_> {
    fn arena_key(&mut self) {
        self.adrp_data(X9, DATA_OFF_ARENA_KEY);
        self.push(enc_ldr_uoff(X0, X9, 0));
    }

    fn set_arena(&mut self, handle: u32) {
        self.arena_key();
        self.push(enc_mov_reg(X1, handle));
        self.bl_extern("pthread_setspecific");
        self.push(enc_cbz(X0, 2));
        self.push(TRAP);
    }

    pub(super) fn emit_enter_arena(&mut self, phase: bool) -> u32 {
        let start = self.align16();
        self.prologue(48, 1);
        self.push(enc_cmp_imm(X0, 0));
        self.push(enc_b_cond(COND_GE, 2));
        self.push(TRAP);
        self.push(enc_mov_reg(X19, X0));

        // Match the runtime switch exactly. Ordinary scopes opt in with
        // CINCH_ARENA=1, while phase scopes opt out with CINCH_ARENA=0.
        for (i, bytes) in b"CINCH_ARENA\0\0\0\0\0".chunks_exact(8).enumerate() {
            emit_imm64(
                &mut self.words,
                X9,
                i64::from_le_bytes(bytes.try_into().unwrap()),
            );
            self.push(enc_str_uoff(X9, SP, 32 + 8 * i as u32));
        }
        self.push(enc_add_imm(X0, SP, 32));
        self.bl_extern("getenv");
        let unset = self.words.len();
        self.push(enc_cbz(X0, 0));
        self.push(enc_ldrb_uoff(X9, X0, 0));
        self.push(enc_cmp_imm(X9, if phase { 48 } else { 49 }));
        let other = self.words.len();
        self.push(enc_b_cond(COND_NE, 0));
        self.push(enc_ldrb_uoff(X9, X0, 1));
        self.push(enc_cmp_imm(X9, 0));
        let disabled = self.words.len();
        self.push(enc_b_cond(0, 0));
        let enter = self.words.len();

        self.push(enc_movz(X0, 1, 0));
        self.push(enc_movz(X1, 40, 0));
        self.bl_extern("calloc");
        self.push(enc_cbnz(X0, 2));
        self.push(TRAP);
        self.push(enc_mov_reg(X20, X0));
        emit_imm64(&mut self.words, X9, MIN_CHUNK);
        self.push(enc_cmp_reg(X19, X9));
        self.push(enc_b_cond(COND_HS, 2));
        self.push(enc_mov_reg(X19, X9));
        self.push(enc_str_uoff(X19, X20, NEXT_SIZE));
        self.arena_key();
        self.bl_extern("pthread_getspecific");
        self.push(enc_str_uoff(X0, X20, PARENT));
        self.set_arena(X20);
        self.push(enc_mov_reg(X0, X20));
        self.epilogue(48, 1);

        let skip = self.words.len();
        let fallback = if phase { enter } else { skip };
        self.words[unset] = enc_cbz(X0, (fallback - unset) as i32);
        self.words[other] = enc_b_cond(COND_NE, (fallback - other) as i32);
        self.words[disabled] = enc_b_cond(
            if phase { COND_EQ } else { COND_NE },
            (skip - disabled) as i32,
        );
        self.push(enc_movz(X0, 0, 0));
        self.epilogue(48, 1);
        start
    }

    pub(super) fn emit_leave_arena(&mut self) -> u32 {
        let start = self.align16();
        self.push(enc_cbnz(X0, 2));
        self.push(enc_ret());
        self.prologue(32, 1);
        self.push(enc_mov_reg(X19, X0));
        self.arena_key();
        self.bl_extern("pthread_getspecific");
        self.push(enc_cmp_reg(X0, X19));
        self.push(enc_b_cond(COND_EQ, 2));
        self.push(TRAP);
        self.push(enc_ldr_uoff(X20, X19, PARENT));
        self.set_arena(X20);
        self.push(enc_ldr_uoff(X20, X19, CHUNK));
        self.push(enc_mov_reg(X0, X19));
        self.bl_extern("free");
        let next = self.words.len();
        self.push(enc_cbz(X20, 5));
        self.push(enc_mov_reg(X0, X20));
        self.push(enc_ldr_uoff(X20, X20, 0));
        self.bl_extern("free");
        self.push(enc_b(next as i32 - self.words.len() as i32));
        self.push(enc_movz(X0, 0, 0));
        self.epilogue(32, 1);
        start
    }

    // x1 is the aligned block size, including the header. Each chunk
    // starts with its predecessor. Zero RC marks a block freed at leave.
    pub(super) fn emit_scoped_alloc(&mut self) -> u32 {
        let start = self.align16();
        self.prologue(48, 2);
        self.push(enc_mov_reg(X19, X1));
        self.arena_key();
        self.bl_extern("pthread_getspecific");
        let heap = self.words.len();
        self.push(enc_cbz(X0, 0));
        self.push(enc_mov_reg(X20, X0));
        self.push(enc_ldr_uoff(X0, X20, CURSOR));
        self.push(enc_ldr_uoff(X9, X20, END));
        self.push(enc_sub_reg(X10, X9, X0));
        self.push(enc_cmp_reg(X10, X19));
        let fits = self.words.len();
        self.push(enc_b_cond(COND_HS, 0));

        self.push(enc_ldr_uoff(X21, X20, NEXT_SIZE));
        self.push(enc_cmp_reg(X21, X19));
        self.push(enc_b_cond(COND_HS, 2));
        self.push(enc_mov_reg(X21, X19));
        self.push(enc_movz(X0, 1, 0));
        self.push(enc_add_imm(X1, X21, 8));
        self.bl_extern("calloc");
        self.push(enc_cbnz(X0, 2));
        self.push(TRAP);
        self.push(enc_ldr_uoff(X9, X20, CHUNK));
        self.push(enc_str_uoff(X9, X0, 0));
        self.push(enc_str_uoff(X0, X20, CHUNK));
        self.push(enc_add_imm(X0, X0, 8));
        self.push(enc_add_reg(X9, X0, X21));
        self.push(enc_str_uoff(X9, X20, END));
        emit_imm64(&mut self.words, X10, MAX_CHUNK);
        self.push(enc_add_reg(X9, X21, X21));
        self.push(enc_cmp_reg(X9, X10));
        self.push(enc_b_cond(COND_LS, 2));
        self.push(enc_mov_reg(X9, X10));
        self.push(enc_str_uoff(X9, X20, NEXT_SIZE));
        self.words[fits] = enc_b_cond(COND_HS, (self.words.len() - fits) as i32);
        self.push(enc_add_reg(X9, X0, X19));
        self.push(enc_str_uoff(X9, X20, CURSOR));
        self.epilogue(48, 2);

        self.words[heap] = enc_cbz(X0, (self.words.len() - heap) as i32);
        self.push(enc_mov_reg(X1, X19));
        self.heap_block();
        self.epilogue(48, 2);
        start
    }

    fn heap_block(&mut self) {
        self.push(enc_movz(X0, 1, 0));
        self.bl_extern("calloc");
        self.push(enc_movz(X9, 1, 0));
        self.push(enc_str_uoff(X9, X0, 0));
    }

    pub(super) fn allocate_block(&mut self) {
        if let Some(target) = self.scoped_alloc {
            self.bl_local(target);
        } else {
            self.heap_block();
        }
    }
}
