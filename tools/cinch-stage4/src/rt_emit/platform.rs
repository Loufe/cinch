//! Darwin platform imports used by standalone executables.
use super::*;

impl RtAsm<'_> {
    pub(super) fn emit_random_bytes(&mut self, new: u32) -> u32 {
        let start = self.align16();
        self.prologue(32, 1);
        self.push(enc_mov_reg(X19, X0));
        self.bl_local(new);
        self.push(enc_mov_reg(X20, X0));
        self.push(enc_ldr_uoff(X0, X20, 0));
        self.push(enc_mov_reg(X1, X19));
        self.bl_extern("arc4random_buf");
        self.push(enc_str_uoff(X19, X20, 8));
        self.push(enc_mov_reg(X0, X20));
        self.epilogue(32, 1);
        start
    }

    pub(super) fn emit_path_operation(&mut self, mkdir: bool) -> u32 {
        const PATH_MAX: u32 = 1024;
        const FRAME: i32 = PATH_MAX as i32 + 32;
        let start = self.align16();
        self.prologue(FRAME, 1);
        self.push(enc_mov_reg(X19, X1));
        // Never mutate a truncated path, including an embedded NUL.
        self.push(enc_ldr_uoff(X9, X0, 8));
        self.push(enc_cmp_imm(X9, PATH_MAX));
        let too_long = self.words.len();
        self.push(0);
        self.push(enc_add_imm(X1, SP, 32));
        self.push(enc_movz(X2, PATH_MAX as u16, 0));
        self.bl_local(self.cstr_copy_off);
        self.push(enc_mov_reg(X2, X0));
        self.push(enc_movz(X1, 0, 0));
        self.push(enc_add_imm(X0, SP, 32));
        self.bl_extern("memchr");
        let nul = self.words.len();
        self.push(0);
        self.push(enc_add_imm(X0, SP, 32));
        if mkdir {
            self.push(enc_movz(X1, 0o777, 0));
        }
        let single = self.words.len();
        self.push(0);
        if mkdir {
            // mkpath_np returns errno directly. An existing directory
            // already satisfies create_dir_all.
            self.bl_extern("mkpath_np");
            self.push(enc_cmp_imm(X0, 17));
            self.push(enc_b_cond(COND_NE, 2));
            self.push(enc_movz(X0, 0, 0));
        } else {
            self.push(enc_movz(X1, 0, 0));
            self.push(enc_movz(X2, 1, 0)); // REMOVEFILE_RECURSIVE
            self.bl_extern("removefile");
        }
        let multi_done = self.words.len();
        self.push(0);
        self.words[single] = enc_cbz(X19, (self.words.len() - single) as i32);
        self.bl_extern(if mkdir { "mkdir" } else { "remove" });
        if !mkdir {
            self.words[multi_done] = enc_b((self.words.len() - multi_done) as i32);
        }
        self.push(enc_cbz(X0, 3));
        self.bl_extern("__error");
        self.push(enc_ldr_w_uoff(X0, X0, 0));
        if mkdir {
            self.words[multi_done] = enc_b((self.words.len() - multi_done) as i32);
        }
        // Match seed/runtime/src/platform.rs io_code on Darwin.
        let success = self.words.len();
        self.push(0);
        self.push(enc_movn(X9, 6, 0)); // -IO_ERROR
        for (errno, code) in [
            (2, 1),
            (1, 2),
            (13, 2),
            (17, 3),
            (20, 4),
            (21, 5),
            (22, 6),
            (35, 8),
            (60, 8),
        ] {
            self.push(enc_cmp_imm(X0, errno));
            self.push(enc_b_cond(COND_NE, 2));
            self.push(enc_movn(X9, code - 1, 0));
        }
        self.push(enc_mov_reg(X0, X9));
        self.push(enc_b(4));
        self.words[too_long] = enc_b_cond(COND_HS, (self.words.len() - too_long) as i32);
        self.push(enc_movn(X0, 6, 0));
        self.push(enc_b(2));
        self.words[nul] = enc_cbnz(X0, (self.words.len() - nul) as i32);
        self.push(enc_movn(X0, 5, 0));
        self.words[success] = enc_cbz(X0, (self.words.len() - success) as i32);
        self.epilogue(FRAME, 1);
        start
    }
}
