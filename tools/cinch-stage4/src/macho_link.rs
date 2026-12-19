//! Phase 5B: Zig-style In-Process Apple Silicon ARM64 Mach-O Linker, Parallel Hardware
//! SHA-256 Ad-Hoc `LC_CODE_SIGNATURE`, APFS `clonefile(2)` Incremental Patcher, and
//! Zero-Disk `MAP_JIT` Native Executor!
//!
//! ZERO `ld64`, ZERO `clang`, ZERO `codesign` subprocesses — emits kernel-executable
//! macOS ARM64 Mach-O binaries and live `MAP_JIT` executable slabs directly in memory!

#[cfg(target_os = "macos")]
use crate::aarch64::{emit_imm64, enc_mov_reg};
use crate::aarch64::{
    enc_add_imm, enc_adrp, enc_bl, enc_br, enc_cbz, enc_ldr_uoff, enc_movz, enc_nop, enc_ret,
    enc_str_uoff, enc_svc, CodeReloc, CodeSlab, RELOC_BL26_EXTERN, RELOC_BL26_RT,
    RELOC_DATA_ADRP_ADD, RELOC_FN_ADRP_ADD, RELOC_RODATA_ADRP_ADD,
};
#[cfg(target_os = "macos")]
use crate::runtime_abi::jit_rt_fn_addr;
use crate::runtime_abi::{DynamicImportTable, RT_COUNT};
use rayon::prelude::*;
#[cfg(target_os = "macos")]
use std::ffi::CString;
use std::fs::{self, OpenOptions};
use std::io::Write;
#[cfg(target_os = "macos")]
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Instant;

const PAGE_SIZE: usize = 0x4000; // 16 KiB Apple Silicon VM page
const CS_PAGE_SIZE: usize = 0x1000; // 4 KiB CodeDirectory hash page
const TEXT_VMADDR: u64 = 0x0000_0001_0000_0000;

// Mach-O constants
const MH_MAGIC_64: u32 = 0xfeed_facf;
const CPU_TYPE_ARM64: u32 = 0x0100_000c;
const MH_EXECUTE: u32 = 2;
const MH_NOUNDEFS: u32 = 0x1;
const MH_DYLDLINK: u32 = 0x4;
const MH_TWOLEVEL: u32 = 0x80;
const MH_PIE: u32 = 0x0020_0000;

const LC_SYMTAB: u32 = 0x2;
const LC_DYSYMTAB: u32 = 0xb;
const LC_LOAD_DYLIB: u32 = 0xc;
const LC_LOAD_DYLINKER: u32 = 0xe;
const LC_SEGMENT_64: u32 = 0x19;
const LC_CODE_SIGNATURE: u32 = 0x1d;
const LC_MAIN: u32 = 0x8000_0028;
const LC_BUILD_VERSION: u32 = 0x32;
const LC_DYLD_CHAINED_FIXUPS: u32 = 0x8000_0034;
const LC_DYLD_EXPORTS_TRIE: u32 = 0x8000_0033;

const VM_PROT_READ: u32 = 1;
const VM_PROT_WRITE: u32 = 2;
const VM_PROT_EXEC: u32 = 4;

const S_NON_LAZY_SYMBOL_POINTERS: u32 = 0x6;
const S_SYMBOL_STUBS: u32 = 0x8;
const SG_READ_ONLY: u32 = 0x10;

const S_ATTR_PURE_INSTRUCTIONS: u32 = 0x8000_0000;
const S_ATTR_SOME_INSTRUCTIONS: u32 = 0x0000_0400;

// Apple Code Signing constants (big-endian in blob!)
const CSMAGIC_EMBEDDED_SIGNATURE: u32 = 0xfade_0cc0;
const CSMAGIC_CODEDIRECTORY: u32 = 0xfade_0c02;
const CSSLOT_CODEDIRECTORY: u32 = 0;
const CS_ADHOC: u32 = 0x0000_0002;
const CS_LINKER_SIGNED: u32 = 0x0002_0000;
const CS_EXECSEG_MAIN_BINARY: u64 = 0x1;

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn pthread_jit_write_protect_np(enabled: libc::c_int);
    fn sys_icache_invalidate(start: *mut libc::c_void, len: usize);
    fn clonefile(src: *const libc::c_char, dst: *const libc::c_char, flags: u32) -> libc::c_int;
}

#[cfg(target_os = "macos")]
#[path = "../../cinch-bootstrap/src/sha256/apple.rs"]
mod apple;
#[cfg(target_os = "macos")]
pub(crate) use apple::digest_bytes as sha256_hardware;

#[cfg(not(target_os = "macos"))]
fn sha256_hardware(_data: &[u8]) -> [u8; 32] {
    [0u8; 32]
}

// ── 1. In-Process `MAP_JIT` Native Apple Silicon Executor ───────────────────

/// Executable `MAP_JIT` memory slab holding compiled ARM64 machine code directly in RAM!
/// Zero disk I/O, zero `ld64`, zero code signing, sub-millisecond edit-to-run!
#[cfg(target_os = "macos")]
pub struct JitSlab {
    ptr: *mut u8,
    byte_len: usize,
    pub load_ms: f64,
}

#[cfg(target_os = "macos")]
unsafe impl Send for JitSlab {}
#[cfg(target_os = "macos")]
unsafe impl Sync for JitSlab {}

#[cfg(target_os = "macos")]
impl JitSlab {
    pub fn from_words(words: &[u32]) -> Result<Self, String> {
        let t0 = Instant::now();
        let raw_bytes = (words.len() * 4).max(16);
        let byte_len = ((raw_bytes + PAGE_SIZE - 1) / PAGE_SIZE) * PAGE_SIZE;

        let ptr = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                byte_len,
                libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC,
                libc::MAP_PRIVATE | libc::MAP_ANON | libc::MAP_JIT,
                -1,
                0,
            )
        };
        if ptr == libc::MAP_FAILED {
            return Err(format!(
                "MAP_JIT mmap({byte_len}) failed: {}",
                std::io::Error::last_os_error()
            ));
        }
        unsafe {
            pthread_jit_write_protect_np(0);
            std::ptr::copy_nonoverlapping(
                words.as_ptr() as *const u8,
                ptr as *mut u8,
                words.len() * 4,
            );
            pthread_jit_write_protect_np(1);
            sys_icache_invalidate(ptr, words.len() * 4);
        }
        Ok(Self {
            ptr: ptr as *mut u8,
            byte_len,
            load_ms: t0.elapsed().as_secs_f64() * 1000.0,
        })
    }

    /// Load a `CodeSlab` with `RELOC_BL26_RT` and `RELOC_RODATA_ADRP_ADD` into an executable
    /// `MAP_JIT` slab (appending in-process host trampolines + `.rodata` right inside the slab!).
    pub fn from_code_slab(code: &CodeSlab, rodata: &[u8]) -> Result<Self, String> {
        let t0 = Instant::now();
        let mut words = code.words.clone();
        while (words.len() & 3) != 0 {
            words.push(enc_nop());
        }
        // Emit 5-word host trampolines (`movz/movk x16, addr; br x16`) for each used `RT_*` helper
        let mut rt_tramp = [u32::MAX; RT_COUNT];
        for r in &code.relocs {
            if r.kind == RELOC_BL26_RT && (r.target_id as usize) < RT_COUNT {
                let id = r.target_id as usize;
                if rt_tramp[id] == u32::MAX {
                    let addr = jit_rt_fn_addr(r.target_id as u16);
                    if addr != 0 {
                        rt_tramp[id] = words.len() as u32;
                        emit_imm64(&mut words, 16, addr as i64);
                        words.push(enc_br(16));
                    }
                }
            }
        }
        for r in &code.relocs {
            if r.kind == RELOC_BL26_RT && (r.target_id as usize) < RT_COUNT {
                let tgt = rt_tramp[r.target_id as usize];
                if tgt != u32::MAX {
                    let delta = (tgt as i64 - r.word_idx as i64) as i32;
                    words[r.word_idx as usize] = enc_bl(delta);
                }
            }
        }
        while (words.len() & 3) != 0 {
            words.push(enc_nop());
        }
        let code_bytes = words.len() * 4;
        let ro_off = align_up(code_bytes, 16);
        let raw_bytes = (ro_off + rodata.len()).max(16);
        let byte_len = align_up(raw_bytes, PAGE_SIZE);

        let ptr = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                byte_len,
                libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC,
                libc::MAP_PRIVATE | libc::MAP_ANON | libc::MAP_JIT,
                -1,
                0,
            )
        };
        if ptr == libc::MAP_FAILED {
            return Err(format!(
                "MAP_JIT mmap({byte_len}) failed: {}",
                std::io::Error::last_os_error()
            ));
        }
        // Patch `RELOC_RODATA_ADRP_ADD` against the live mmap base address!
        let base_va = ptr as u64;
        for r in &code.relocs {
            if r.kind == RELOC_RODATA_ADRP_ADD {
                let pc = base_va + (r.word_idx as u64) * 4;
                let tgt_va = base_va + (ro_off as u64) + (r.target_id as u64);
                let page_delta = (((tgt_va & !0xfff) as i64) - ((pc & !0xfff) as i64)) >> 12;
                let page_off = (tgt_va & 0xfff) as u32;
                let rd = words[r.word_idx as usize] & 31;
                words[r.word_idx as usize] = enc_adrp(rd, page_delta as i32);
                words[r.word_idx as usize + 1] = enc_add_imm(rd, rd, page_off);
            }
        }
        unsafe {
            pthread_jit_write_protect_np(0);
            std::ptr::copy_nonoverlapping(words.as_ptr() as *const u8, ptr as *mut u8, code_bytes);
            if !rodata.is_empty() {
                std::ptr::copy_nonoverlapping(
                    rodata.as_ptr(),
                    (ptr as *mut u8).add(ro_off),
                    rodata.len(),
                );
            }
            pthread_jit_write_protect_np(1);
            sys_icache_invalidate(ptr, code_bytes);
        }
        Ok(Self {
            ptr: ptr as *mut u8,
            byte_len,
            load_ms: t0.elapsed().as_secs_f64() * 1000.0,
        })
    }

    #[inline]
    pub unsafe fn fn0_i64(&self, word_offset: u32) -> extern "C" fn() -> i64 {
        let addr = self.ptr.add((word_offset as usize) * 4);
        std::mem::transmute(addr)
    }

    #[inline]
    pub unsafe fn fn1_i64(&self, word_offset: u32) -> extern "C" fn(i64) -> i64 {
        let addr = self.ptr.add((word_offset as usize) * 4);
        std::mem::transmute(addr)
    }

    #[inline]
    pub unsafe fn fn2_i64(&self, word_offset: u32) -> extern "C" fn(i64, i64) -> i64 {
        let addr = self.ptr.add((word_offset as usize) * 4);
        std::mem::transmute(addr)
    }

    #[inline]
    pub fn byte_len(&self) -> usize {
        self.byte_len
    }
}

#[cfg(target_os = "macos")]
impl Drop for JitSlab {
    fn drop(&mut self) {
        if !self.ptr.is_null() && self.byte_len > 0 {
            unsafe {
                libc::munmap(self.ptr as *mut libc::c_void, self.byte_len);
            }
        }
    }
}

// ── 2. In-Process ARM64 Mach-O Emitter + Parallel Hardware SHA-256 Signing ──

#[inline]
fn align_up(v: usize, align: usize) -> usize {
    (v + align - 1) & !(align - 1)
}

#[inline]
fn put_u32_le(buf: &mut [u8], off: usize, v: u32) {
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

#[inline]
fn put_u64_le(buf: &mut [u8], off: usize, v: u64) {
    buf[off..off + 8].copy_from_slice(&v.to_le_bytes());
}

#[inline]
fn put_u32_be(buf: &mut [u8], off: usize, v: u32) {
    buf[off..off + 4].copy_from_slice(&v.to_be_bytes());
}

#[inline]
fn put_u64_be(buf: &mut [u8], off: usize, v: u64) {
    buf[off..off + 8].copy_from_slice(&v.to_be_bytes());
}

#[inline]
fn put_fixed_str16(buf: &mut [u8], off: usize, s: &[u8]) {
    let n = s.len().min(16);
    buf[off..off + n].copy_from_slice(&s[..n]);
}

pub struct MachoEmitStats {
    pub total_bytes: usize,
    pub code_bytes: usize,
    pub num_cs_pages: usize,
    pub layout_ms: f64,
    pub sign_ms: f64,
    pub write_ms: f64,
}

/// `MmapSlab` wrapper with exact byte length (parallel page faults, zero single-threaded memset!).
pub struct MachoImage {
    slab: crate::slab::MmapSlab,
    len: usize,
}

impl MachoImage {
    #[inline]
    pub fn as_slice(&self) -> &[u8] {
        &self.slab.as_slice()[..self.len]
    }
    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }
}

/// Build an in-memory, kernel-executable, ad-hoc SHA-256 signed Apple Silicon arm64 Mach-O
/// binary directly from `CodeSlab` (optionally with an entry trampoline calling `entry_word_off`
/// and exiting with its return value via macOS `exit(2)` syscall `svc #0x80`!).
pub fn build_macho_arm64_image(
    code_words: &[u32],
    entry_fn_word_offset: Option<u32>,
    ident: &str,
) -> (MachoImage, MachoEmitStats) {
    let t_lay = Instant::now();

    // Optional 8-word `_start` trampoline at offset 0 of `__text`:
    //   bl <entry_fn>        (or mov x0, #0)
    //   mov x16, #1          (macOS SYS_exit)
    //   svc #0x80
    //   ret
    let mut trampoline = [enc_nop(); 8];
    if let Some(target_w) = entry_fn_word_offset {
        let delta = (8 + target_w as i64) as i32;
        trampoline[0] = enc_bl(delta);
        trampoline[1] = enc_movz(16, 1, 0); // SYS_exit = 1
        trampoline[2] = enc_svc(0x80);
        trampoline[3] = enc_ret();
    } else {
        trampoline[0] = enc_movz(0, 0, 0);
        trampoline[1] = enc_movz(16, 1, 0);
        trampoline[2] = enc_svc(0x80);
        trampoline[3] = enc_ret();
    }

    let total_code_words = trampoline.len() + code_words.len();
    let code_bytes = total_code_words * 4;

    // Load commands layout:
    // 1. LC_SEGMENT_64 __PAGEZERO    (72 B)
    // 2. LC_SEGMENT_64 __TEXT + __text (72 + 80 = 152 B)
    // 3. LC_SEGMENT_64 __LINKEDIT    (72 B)
    // 4. LC_LOAD_DYLINKER            (32 B: header 12 + "/usr/lib/dyld\0" padded to 8B)
    // 5. LC_LOAD_DYLIB               (56 B: header 24 + "/usr/lib/libSystem.B.dylib\0" padded to 8B)
    // 6. LC_BUILD_VERSION            (24 B)
    // 7. LC_MAIN                     (24 B)
    // 8. LC_SYMTAB                   (24 B)
    // 9. LC_DYSYMTAB                 (80 B)
    // 10. LC_CODE_SIGNATURE          (16 B)
    let cmd_pagezero = 72usize;
    let cmd_text = 72 + 80;
    let cmd_linkedit = 72;
    let dylinker_path = b"/usr/lib/dyld\0";
    let cmd_dylinker = align_up(12 + dylinker_path.len(), 8);
    let dylib_path = b"/usr/lib/libSystem.B.dylib\0";
    let cmd_dylib = align_up(24 + dylib_path.len(), 8);
    let cmd_build_ver = 24;
    let cmd_main = 24;
    let cmd_symtab = 24;
    let cmd_dysymtab = 80;
    let cmd_codesig = 16;

    let ncmds: u32 = 10;
    let sizeofcmds = cmd_pagezero
        + cmd_text
        + cmd_linkedit
        + cmd_dylinker
        + cmd_dylib
        + cmd_build_ver
        + cmd_main
        + cmd_symtab
        + cmd_dysymtab
        + cmd_codesig;

    let header_and_cmds = 32 + sizeofcmds;
    let text_off = align_up(header_and_cmds, 16);
    let text_seg_size = align_up(text_off + code_bytes, PAGE_SIZE);

    // `__LINKEDIT` starts at `text_seg_size`:
    //   [strtab: 8 bytes "\0"] -> codesig_off (16-byte aligned!)
    let linkedit_off = text_seg_size;
    let strtab_off = linkedit_off;
    let strtab_size = 8usize;
    let codesig_off = align_up(strtab_off + strtab_size, 16);

    // Compute exact `LC_CODE_SIGNATURE` size (SuperBlob + CodeDirectory v0x20400 + nCodeSlots * 32B)
    let ident_bytes = ident.as_bytes();
    let ident_len_nul = ident_bytes.len() + 1;
    let n_code_slots = (codesig_off + CS_PAGE_SIZE - 1) / CS_PAGE_SIZE;
    let cd_header_len = 88usize; // CS_CodeDirectory version 0x20400 (with execSegBase/Limit/Flags!)
    let cd_ident_off = cd_header_len;
    let cd_hash_off = cd_ident_off + ident_len_nul;
    let cd_len = cd_hash_off + n_code_slots * 32;
    let superblob_hdr = 12 + 8; // magic(4) + length(4) + count(4) + 1 BlobIndex(8)
    let codesig_size = align_up(superblob_hdr + cd_len, 16);

    let linkedit_filesize = (codesig_off - linkedit_off) + codesig_size;
    let linkedit_vmsize = align_up(linkedit_filesize, PAGE_SIZE);
    let total_file_size = linkedit_off + linkedit_filesize;

    let mut slab = crate::slab::MmapSlab::alloc_zeroed_pages(total_file_size)
        .expect("mmap Mach-O image");
    let mut img = unsafe { std::slice::from_raw_parts_mut(slab.as_mut_ptr(), total_file_size) };

    // ── Write Mach-O 64-bit Header ──
    put_u32_le(&mut img, 0, MH_MAGIC_64);
    put_u32_le(&mut img, 4, CPU_TYPE_ARM64);
    put_u32_le(&mut img, 8, 0);
    put_u32_le(&mut img, 12, MH_EXECUTE);
    put_u32_le(&mut img, 16, ncmds);
    put_u32_le(&mut img, 20, sizeofcmds as u32);
    put_u32_le(&mut img, 24, MH_NOUNDEFS | MH_DYLDLINK | MH_TWOLEVEL | MH_PIE);
    put_u32_le(&mut img, 28, 0);

    let mut cur = 32usize;

    // 1. __PAGEZERO
    put_u32_le(&mut img, cur, LC_SEGMENT_64);
    put_u32_le(&mut img, cur + 4, cmd_pagezero as u32);
    put_fixed_str16(&mut img, cur + 8, b"__PAGEZERO");
    put_u64_le(&mut img, cur + 24, 0);
    put_u64_le(&mut img, cur + 32, TEXT_VMADDR);
    cur += cmd_pagezero;

    // 2. __TEXT + __text
    put_u32_le(&mut img, cur, LC_SEGMENT_64);
    put_u32_le(&mut img, cur + 4, cmd_text as u32);
    put_fixed_str16(&mut img, cur + 8, b"__TEXT");
    put_u64_le(&mut img, cur + 24, TEXT_VMADDR);
    put_u64_le(&mut img, cur + 32, text_seg_size as u64);
    put_u64_le(&mut img, cur + 40, 0);
    put_u64_le(&mut img, cur + 48, text_seg_size as u64);
    put_u32_le(&mut img, cur + 56, VM_PROT_READ | VM_PROT_EXEC);
    put_u32_le(&mut img, cur + 60, VM_PROT_READ | VM_PROT_EXEC);
    put_u32_le(&mut img, cur + 64, 1); // nsects
    // section_64 __text
    let s = cur + 72;
    put_fixed_str16(&mut img, s, b"__text");
    put_fixed_str16(&mut img, s + 16, b"__TEXT");
    put_u64_le(&mut img, s + 32, TEXT_VMADDR + text_off as u64);
    put_u64_le(&mut img, s + 40, code_bytes as u64);
    put_u32_le(&mut img, s + 48, text_off as u32);
    put_u32_le(&mut img, s + 52, 4); // 2^4 = 16-byte align
    put_u32_le(&mut img, s + 64, S_ATTR_PURE_INSTRUCTIONS | S_ATTR_SOME_INSTRUCTIONS);
    cur += cmd_text;

    // 3. __LINKEDIT
    put_u32_le(&mut img, cur, LC_SEGMENT_64);
    put_u32_le(&mut img, cur + 4, cmd_linkedit as u32);
    put_fixed_str16(&mut img, cur + 8, b"__LINKEDIT");
    put_u64_le(&mut img, cur + 24, TEXT_VMADDR + text_seg_size as u64);
    put_u64_le(&mut img, cur + 32, linkedit_vmsize as u64);
    put_u64_le(&mut img, cur + 40, linkedit_off as u64);
    put_u64_le(&mut img, cur + 48, linkedit_filesize as u64);
    put_u32_le(&mut img, cur + 56, VM_PROT_READ);
    put_u32_le(&mut img, cur + 60, VM_PROT_READ);
    cur += cmd_linkedit;

    // 4. LC_LOAD_DYLINKER
    put_u32_le(&mut img, cur, LC_LOAD_DYLINKER);
    put_u32_le(&mut img, cur + 4, cmd_dylinker as u32);
    put_u32_le(&mut img, cur + 8, 12);
    img[cur + 12..cur + 12 + dylinker_path.len()].copy_from_slice(dylinker_path);
    cur += cmd_dylinker;

    // 5. LC_LOAD_DYLIB (/usr/lib/libSystem.B.dylib)
    put_u32_le(&mut img, cur, LC_LOAD_DYLIB);
    put_u32_le(&mut img, cur + 4, cmd_dylib as u32);
    put_u32_le(&mut img, cur + 8, 24);
    put_u32_le(&mut img, cur + 12, 2);
    put_u32_le(&mut img, cur + 16, 0x0547_0000); // 1351.0.0
    put_u32_le(&mut img, cur + 20, 0x0001_0000); // 1.0.0
    img[cur + 24..cur + 24 + dylib_path.len()].copy_from_slice(dylib_path);
    cur += cmd_dylib;

    // 6. LC_BUILD_VERSION (macOS 14.0 / SDK 15.0)
    put_u32_le(&mut img, cur, LC_BUILD_VERSION);
    put_u32_le(&mut img, cur + 4, cmd_build_ver as u32);
    put_u32_le(&mut img, cur + 8, 1); // PLATFORM_MACOS
    put_u32_le(&mut img, cur + 12, 0x000e_0000); // 14.0.0
    put_u32_le(&mut img, cur + 16, 0x000f_0000); // 15.0.0
    put_u32_le(&mut img, cur + 20, 0);
    cur += cmd_build_ver;

    // 7. LC_MAIN
    put_u32_le(&mut img, cur, LC_MAIN);
    put_u32_le(&mut img, cur + 4, cmd_main as u32);
    put_u64_le(&mut img, cur + 8, text_off as u64);
    put_u64_le(&mut img, cur + 16, 0);
    cur += cmd_main;

    // 8. LC_SYMTAB
    put_u32_le(&mut img, cur, LC_SYMTAB);
    put_u32_le(&mut img, cur + 4, cmd_symtab as u32);
    put_u32_le(&mut img, cur + 8, strtab_off as u32);
    put_u32_le(&mut img, cur + 12, 0);
    put_u32_le(&mut img, cur + 16, strtab_off as u32);
    put_u32_le(&mut img, cur + 20, strtab_size as u32);
    cur += cmd_symtab;

    // 9. LC_DYSYMTAB
    put_u32_le(&mut img, cur, LC_DYSYMTAB);
    put_u32_le(&mut img, cur + 4, cmd_dysymtab as u32);
    cur += cmd_dysymtab;

    // 10. LC_CODE_SIGNATURE
    put_u32_le(&mut img, cur, LC_CODE_SIGNATURE);
    put_u32_le(&mut img, cur + 4, cmd_codesig as u32);
    put_u32_le(&mut img, cur + 8, codesig_off as u32);
    put_u32_le(&mut img, cur + 12, codesig_size as u32);

    // ── Copy trampoline + compiled ARM64 machine code into `__text` (parallel for large images!) ──
    let tramp_bytes = unsafe {
        std::slice::from_raw_parts(trampoline.as_ptr() as *const u8, trampoline.len() * 4)
    };
    img[text_off..text_off + tramp_bytes.len()].copy_from_slice(tramp_bytes);
    let code_dst_off = text_off + tramp_bytes.len();
    let src_code_bytes = unsafe {
        std::slice::from_raw_parts(code_words.as_ptr() as *const u8, code_words.len() * 4)
    };
    if src_code_bytes.len() >= 262_144 {
        img[code_dst_off..code_dst_off + src_code_bytes.len()]
            .par_chunks_mut(131_072)
            .zip(src_code_bytes.par_chunks(131_072))
            .for_each(|(d, s)| d.copy_from_slice(s));
    } else {
        img[code_dst_off..code_dst_off + src_code_bytes.len()].copy_from_slice(src_code_bytes);
    }
    let layout_ms = t_lay.elapsed().as_secs_f64() * 1000.0;

    // ── Parallel 18-core hardware SHA-256 ad-hoc `LC_CODE_SIGNATURE` (chunked for zero scheduling overhead!) ──
    let t_sign = Instant::now();
    // SuperBlob header
    put_u32_be(img, codesig_off, CSMAGIC_EMBEDDED_SIGNATURE);
    put_u32_be(img, codesig_off + 4, (superblob_hdr + cd_len) as u32);
    put_u32_be(img, codesig_off + 8, 1); // count = 1
    put_u32_be(img, codesig_off + 12, CSSLOT_CODEDIRECTORY);
    put_u32_be(img, codesig_off + 16, superblob_hdr as u32);

    // CS_CodeDirectory v0x20400 (88 bytes)
    let cd = codesig_off + superblob_hdr;
    put_u32_be(img, cd, CSMAGIC_CODEDIRECTORY);
    put_u32_be(img, cd + 4, cd_len as u32);
    put_u32_be(img, cd + 8, 0x0002_0400); // version 2.4.0 (execSeg)
    put_u32_be(img, cd + 12, CS_ADHOC | CS_LINKER_SIGNED);
    put_u32_be(img, cd + 16, cd_hash_off as u32);
    put_u32_be(img, cd + 20, cd_ident_off as u32);
    put_u32_be(img, cd + 24, 0); // nSpecialSlots
    put_u32_be(img, cd + 28, n_code_slots as u32);
    put_u32_be(img, cd + 32, codesig_off as u32); // codeLimit
    img[cd + 36] = 32; // hashSize = SHA256
    img[cd + 37] = 2;  // hashType = SHA256
    img[cd + 38] = 0;  // platform
    img[cd + 39] = 12; // pageSize = log2(4096)
    put_u32_be(img, cd + 40, 0); // spare2
    put_u32_be(img, cd + 44, 0); // scatterOffset
    put_u32_be(img, cd + 48, 0); // teamOffset
    put_u32_be(img, cd + 52, 0); // spare3
    put_u64_be(img, cd + 56, 0); // codeLimit64
    put_u64_be(img, cd + 64, 0); // execSegBase
    put_u64_be(img, cd + 72, text_seg_size as u64); // execSegLimit
    put_u64_be(img, cd + 80, CS_EXECSEG_MAIN_BINARY); // execSegFlags

    // Identifier + NUL
    img[cd + cd_ident_off..cd + cd_ident_off + ident_bytes.len()].copy_from_slice(ident_bytes);
    img[cd + cd_ident_off + ident_bytes.len()] = 0;

    // Write SHA-256 digests directly into `img[h_base..]` in 72 coarse parallel chunks (zero Vec alloc!)
    let h_base = cd + cd_hash_off;
    let img_ptr = img.as_mut_ptr() as usize;
    let slots_per_chunk = ((n_code_slots + 71) / 72).max(1);
    (0..n_code_slots).into_par_iter().step_by(slots_per_chunk).for_each(|s0| {
        let s1 = (s0 + slots_per_chunk).min(n_code_slots);
        let src_base = img_ptr as *const u8;
        let dst_base = (img_ptr + h_base) as *mut u8;
        for slot in s0..s1 {
            let p_start = slot * CS_PAGE_SIZE;
            let p_end = (p_start + CS_PAGE_SIZE).min(codesig_off);
            let page = unsafe { std::slice::from_raw_parts(src_base.add(p_start), p_end - p_start) };
            let digest = sha256_hardware(page);
            unsafe {
                std::ptr::copy_nonoverlapping(digest.as_ptr(), dst_base.add(slot * 32), 32);
            }
        }
    });
    let sign_ms = t_sign.elapsed().as_secs_f64() * 1000.0;

    let stats = MachoEmitStats {
        total_bytes: total_file_size,
        code_bytes,
        num_cs_pages: n_code_slots,
        layout_ms,
        sign_ms,
        write_ms: 0.0,
    };
    (MachoImage { slab, len: total_file_size }, stats)
}

#[inline]
fn put_str16(buf: &mut [u8], off: usize, s: &str) {
    let b = s.as_bytes();
    let n = b.len().min(16);
    buf[off..off + n].copy_from_slice(&b[..n]);
}

/// Build an in-memory, ad-hoc SHA-256 signed **DYNAMIC** macOS arm64 Mach-O executable
/// with real `LC_DYLD_CHAINED_FIXUPS` symbol bindings, `__DATA_CONST,__got`, `__TEXT,__stubs`
/// (`adrp x16; ldr x16; br x16`), and `__TEXT,__const` `.rodata`!
///
/// Layout inside `__TEXT`:
/// - `code_words` starts at `text_off` (`0x1000`, 4 KiB aligned).
/// - `stubs` (`3` words = `12` bytes per import) immediately follow `code_words` at `stub_word_off = code_words.len()`.
/// - `rodata` (8-byte aligned) immediately follows `stubs` at `rodata_off = text_off + (code_words.len() + n_imports * 3) * 4`.
///
/// Callers can `bl` directly to stub `i` at word offset `code_words.len() + i * 3`!
pub fn build_macho_arm64_dynamic_image(
    code_words: &[u32],
    entry_word_off: u32,
    imports: &DynamicImportTable,
    ident: &str,
) -> (MachoImage, MachoEmitStats) {
    let t0 = Instant::now();
    let n_imports = imports.imports.len();
    let n_libs = imports.libs.len().max(1);

    let text_off: usize = 0x1000;
    let stub_words_len = n_imports * 3;
    let stubs_off = text_off + code_words.len() * 4;
    let rodata_off = align_up(stubs_off + stub_words_len * 4, 8);
    let text_seg_size = align_up(rodata_off + imports.rodata.len().max(8), PAGE_SIZE);

    let data_const_off = text_seg_size;
    let data_const_vmaddr = TEXT_VMADDR + data_const_off as u64;
    let got_size = (n_imports * 8).max(8);
    let data_const_seg_size = PAGE_SIZE; // 16 KiB page (covers up to 2,048 GOT import slots)

    // ── Build `LC_DYLD_CHAINED_FIXUPS` payload in memory ──
    let mut fixups = Vec::with_capacity(256 + n_imports * 32);
    // Reserve 32-byte header (28 bytes + 4 pad)
    fixups.resize(32, 0u8);
    let starts_offset = 32u32;
    // dyld_chained_starts_in_image: seg_count = 4 (__PAGEZERO, __TEXT, __DATA_CONST, __LINKEDIT)
    let seg_starts_rel = 4 + 4 * 4; // 20 bytes from starts_offset
    fixups.extend_from_slice(&4u32.to_le_bytes()); // seg_count = 4
    fixups.extend_from_slice(&0u32.to_le_bytes()); // seg 0 (__PAGEZERO)
    fixups.extend_from_slice(&0u32.to_le_bytes()); // seg 1 (__TEXT)
    fixups.extend_from_slice(&(seg_starts_rel as u32).to_le_bytes()); // seg 2 (__DATA_CONST)
    fixups.extend_from_slice(&0u32.to_le_bytes()); // seg 3 (__LINKEDIT)

    // dyld_chained_starts_in_segment for __DATA_CONST (24 bytes)
    fixups.extend_from_slice(&24u32.to_le_bytes()); // size
    fixups.extend_from_slice(&(PAGE_SIZE as u16).to_le_bytes()); // page_size = 16384
    fixups.extend_from_slice(&2u16.to_le_bytes()); // pointer_format = DYLD_CHAINED_PTR_64 (2)
    fixups.extend_from_slice(&(data_const_off as u64).to_le_bytes()); // segment_offset
    fixups.extend_from_slice(&0u32.to_le_bytes()); // max_valid_pointer
    let page_count: u16 = if n_imports > 0 { 1 } else { 0 };
    fixups.extend_from_slice(&page_count.to_le_bytes());
    fixups.extend_from_slice(&0u16.to_le_bytes()); // page_start[0] = 0 (offset 0 of __DATA_CONST!)

    while (fixups.len() & 3) != 0 {
        fixups.push(0);
    }
    let imports_offset = fixups.len() as u32;

    // Build symbol string table (offset 0 is empty "") & dyld_chained_import array
    let mut sym_pool = vec![0u8];
    for im in &imports.imports {
        let name_off = sym_pool.len() as u32;
        sym_pool.push(b'_'); // macOS C symbol prefix!
        sym_pool.extend_from_slice(im.c_name.as_bytes());
        sym_pool.push(0);
        // dyld_chained_import: bits 0..8 = lib_ordinal, bit 8 = weak_import, bits 9..32 = name_offset
        let entry: u32 = ((name_off & 0x7f_ffff) << 9) | ((im.lib_ordinal as u32) & 0xff);
        fixups.extend_from_slice(&entry.to_le_bytes());
    }
    let symbols_offset = fixups.len() as u32;
    fixups.extend_from_slice(&sym_pool);
    while (fixups.len() & 7) != 0 {
        fixups.push(0);
    }

    // Patch dyld_chained_fixups_header
    put_u32_le(&mut fixups, 0, 0); // fixups_version = 0
    put_u32_le(&mut fixups, 4, starts_offset);
    put_u32_le(&mut fixups, 8, imports_offset);
    put_u32_le(&mut fixups, 12, symbols_offset);
    put_u32_le(&mut fixups, 16, n_imports as u32);
    put_u32_le(&mut fixups, 20, 1); // DYLD_CHAINED_IMPORT
    put_u32_le(&mut fixups, 24, 0); // symbols_format = 0

    // Minimal empty exports trie (8 zero bytes)
    let exports_trie = [0u8; 8];

    let linkedit_off = data_const_off + data_const_seg_size;
    let linkedit_vmaddr = TEXT_VMADDR + linkedit_off as u64;
    let fixups_off = linkedit_off;
    let exports_off = fixups_off + fixups.len();
    let codesig_off = align_up(exports_off + exports_trie.len(), 16);

    let ident_bytes = ident.as_bytes();
    let n_code_slots = (codesig_off + CS_PAGE_SIZE - 1) / CS_PAGE_SIZE;
    let cd_ident_off: usize = 88;
    let cd_hash_off = cd_ident_off + ident_bytes.len() + 1;
    let cd_len = cd_hash_off + n_code_slots * 32;
    let superblob_len = 12 + 8 + cd_len;
    let total_file_size = align_up(codesig_off + superblob_len, 16);
    let linkedit_file_size = total_file_size - linkedit_off;
    let linkedit_vm_size = align_up(linkedit_file_size, PAGE_SIZE);

    // Load command sizes
    let seg_pagezero_sz = 72usize;
    let seg_text_sz = 72 + 80 * 3; // __text, __stubs, __const
    let seg_data_const_sz = 72 + 80; // __got
    let seg_linkedit_sz = 72usize;
    let lc_fixups_sz = 16usize;
    let lc_exports_sz = 16usize;
    let lc_dylinker_path = b"/usr/lib/dyld\0";
    let lc_dylinker_sz = align_up(12 + lc_dylinker_path.len(), 8);
    let lc_build_sz = 24usize;
    let lc_main_sz = 24usize;
    let mut lc_dylibs_sz = 0usize;
    for lib in &imports.libs {
        lc_dylibs_sz += align_up(24 + lib.len() + 1, 8);
    }
    let lc_codesig_sz = 16usize;

    let ncmds = (10 + n_libs) as u32;
    let sizeofcmds = (seg_pagezero_sz
        + seg_text_sz
        + seg_data_const_sz
        + seg_linkedit_sz
        + lc_fixups_sz
        + lc_exports_sz
        + lc_dylinker_sz
        + lc_build_sz
        + lc_main_sz
        + lc_dylibs_sz
        + lc_codesig_sz) as u32;

    let mut slab = crate::slab::MmapSlab::alloc_zeroed_pages(total_file_size)
        .expect("mmap dynamic Mach-O");
    let img = unsafe { std::slice::from_raw_parts_mut(slab.as_mut_ptr(), total_file_size) };

    // ── mach_header_64 ──
    put_u32_le(img, 0, MH_MAGIC_64);
    put_u32_le(img, 4, CPU_TYPE_ARM64);
    put_u32_le(img, 8, 0);
    put_u32_le(img, 12, MH_EXECUTE);
    put_u32_le(img, 16, ncmds);
    put_u32_le(img, 20, sizeofcmds);
    put_u32_le(img, 24, MH_NOUNDEFS | MH_DYLDLINK | MH_TWOLEVEL | MH_PIE);
    put_u32_le(img, 28, 0);

    let mut cur = 32usize;

    // 1. __PAGEZERO
    put_u32_le(img, cur, LC_SEGMENT_64);
    put_u32_le(img, cur + 4, seg_pagezero_sz as u32);
    put_str16(img, cur + 8, "__PAGEZERO");
    put_u64_le(img, cur + 24, 0);
    put_u64_le(img, cur + 32, TEXT_VMADDR);
    cur += seg_pagezero_sz;

    // 2. __TEXT (__text, __stubs, __const)
    put_u32_le(img, cur, LC_SEGMENT_64);
    put_u32_le(img, cur + 4, seg_text_sz as u32);
    put_str16(img, cur + 8, "__TEXT");
    put_u64_le(img, cur + 24, TEXT_VMADDR);
    put_u64_le(img, cur + 32, text_seg_size as u64);
    put_u64_le(img, cur + 40, 0);
    put_u64_le(img, cur + 48, text_seg_size as u64);
    put_u32_le(img, cur + 56, VM_PROT_READ | VM_PROT_EXEC);
    put_u32_le(img, cur + 60, VM_PROT_READ | VM_PROT_EXEC);
    put_u32_le(img, cur + 64, 3);
    let mut s = cur + 72;
    // __text
    put_str16(img, s, "__text");
    put_str16(img, s + 16, "__TEXT");
    put_u64_le(img, s + 32, TEXT_VMADDR + text_off as u64);
    put_u64_le(img, s + 40, (code_words.len() * 4) as u64);
    put_u32_le(img, s + 48, text_off as u32);
    put_u32_le(img, s + 52, 2);
    put_u32_le(img, s + 64, S_ATTR_PURE_INSTRUCTIONS | S_ATTR_SOME_INSTRUCTIONS);
    s += 80;
    // __stubs
    put_str16(img, s, "__stubs");
    put_str16(img, s + 16, "__TEXT");
    put_u64_le(img, s + 32, TEXT_VMADDR + stubs_off as u64);
    put_u64_le(img, s + 40, (stub_words_len * 4) as u64);
    put_u32_le(img, s + 48, stubs_off as u32);
    put_u32_le(img, s + 52, 2);
    put_u32_le(img, s + 64, S_SYMBOL_STUBS | S_ATTR_PURE_INSTRUCTIONS | S_ATTR_SOME_INSTRUCTIONS);
    put_u32_le(img, s + 72, 12); // reserved2 = stub size (12 bytes)
    s += 80;
    // __const (.rodata)
    put_str16(img, s, "__const");
    put_str16(img, s + 16, "__TEXT");
    put_u64_le(img, s + 32, TEXT_VMADDR + rodata_off as u64);
    put_u64_le(img, s + 40, imports.rodata.len() as u64);
    put_u32_le(img, s + 48, rodata_off as u32);
    put_u32_le(img, s + 52, 3);
    cur += seg_text_sz;

    // 3. __DATA_CONST (__got)
    put_u32_le(img, cur, LC_SEGMENT_64);
    put_u32_le(img, cur + 4, seg_data_const_sz as u32);
    put_str16(img, cur + 8, "__DATA_CONST");
    put_u64_le(img, cur + 24, data_const_vmaddr);
    put_u64_le(img, cur + 32, data_const_seg_size as u64);
    put_u64_le(img, cur + 40, data_const_off as u64);
    put_u64_le(img, cur + 48, data_const_seg_size as u64);
    put_u32_le(img, cur + 56, VM_PROT_READ | VM_PROT_WRITE);
    put_u32_le(img, cur + 60, VM_PROT_READ | VM_PROT_WRITE);
    put_u32_le(img, cur + 64, 1);
    put_u32_le(img, cur + 68, SG_READ_ONLY);
    let gs = cur + 72;
    put_str16(img, gs, "__got");
    put_str16(img, gs + 16, "__DATA_CONST");
    put_u64_le(img, gs + 32, data_const_vmaddr);
    put_u64_le(img, gs + 40, got_size as u64);
    put_u32_le(img, gs + 48, data_const_off as u32);
    put_u32_le(img, gs + 52, 3);
    put_u32_le(img, gs + 64, S_NON_LAZY_SYMBOL_POINTERS);
    cur += seg_data_const_sz;

    // 4. __LINKEDIT
    put_u32_le(img, cur, LC_SEGMENT_64);
    put_u32_le(img, cur + 4, seg_linkedit_sz as u32);
    put_str16(img, cur + 8, "__LINKEDIT");
    put_u64_le(img, cur + 24, linkedit_vmaddr);
    put_u64_le(img, cur + 32, linkedit_vm_size as u64);
    put_u64_le(img, cur + 40, linkedit_off as u64);
    put_u64_le(img, cur + 48, linkedit_file_size as u64);
    put_u32_le(img, cur + 56, VM_PROT_READ);
    put_u32_le(img, cur + 60, VM_PROT_READ);
    cur += seg_linkedit_sz;

    // 5. LC_DYLD_CHAINED_FIXUPS
    put_u32_le(img, cur, LC_DYLD_CHAINED_FIXUPS);
    put_u32_le(img, cur + 4, lc_fixups_sz as u32);
    put_u32_le(img, cur + 8, fixups_off as u32);
    put_u32_le(img, cur + 12, fixups.len() as u32);
    cur += lc_fixups_sz;

    // 6. LC_DYLD_EXPORTS_TRIE
    put_u32_le(img, cur, LC_DYLD_EXPORTS_TRIE);
    put_u32_le(img, cur + 4, lc_exports_sz as u32);
    put_u32_le(img, cur + 8, exports_off as u32);
    put_u32_le(img, cur + 12, exports_trie.len() as u32);
    cur += lc_exports_sz;

    // 7. LC_LOAD_DYLINKER
    put_u32_le(img, cur, LC_LOAD_DYLINKER);
    put_u32_le(img, cur + 4, lc_dylinker_sz as u32);
    put_u32_le(img, cur + 8, 12);
    img[cur + 12..cur + 12 + lc_dylinker_path.len()].copy_from_slice(lc_dylinker_path);
    cur += lc_dylinker_sz;

    // 8. LC_BUILD_VERSION (macOS 14.0)
    put_u32_le(img, cur, LC_BUILD_VERSION);
    put_u32_le(img, cur + 4, lc_build_sz as u32);
    put_u32_le(img, cur + 8, 1);
    put_u32_le(img, cur + 12, 0x000e_0000);
    put_u32_le(img, cur + 16, 0x000e_0000);
    put_u32_le(img, cur + 20, 0);
    cur += lc_build_sz;

    // 9. LC_MAIN
    put_u32_le(img, cur, LC_MAIN);
    put_u32_le(img, cur + 4, lc_main_sz as u32);
    put_u64_le(img, cur + 8, (text_off + (entry_word_off as usize) * 4) as u64);
    put_u64_le(img, cur + 16, 0);
    cur += lc_main_sz;

    // 10..10+n_libs: LC_LOAD_DYLIB
    for lib in &imports.libs {
        let cmd_sz = align_up(24 + lib.len() + 1, 8);
        put_u32_le(img, cur, LC_LOAD_DYLIB);
        put_u32_le(img, cur + 4, cmd_sz as u32);
        put_u32_le(img, cur + 8, 24);
        put_u32_le(img, cur + 12, 2);
        put_u32_le(img, cur + 16, 0x0001_0000);
        put_u32_le(img, cur + 20, 0x0001_0000);
        img[cur + 24..cur + 24 + lib.len()].copy_from_slice(lib.as_bytes());
        cur += cmd_sz;
    }

    // Last: LC_CODE_SIGNATURE
    put_u32_le(img, cur, LC_CODE_SIGNATURE);
    put_u32_le(img, cur + 4, lc_codesig_sz as u32);
    put_u32_le(img, cur + 8, codesig_off as u32);
    put_u32_le(img, cur + 12, superblob_len as u32);

    // ── Write __text, __stubs, __const (.rodata), __got, and __LINKEDIT ──
    let code_bytes_slice = unsafe {
        std::slice::from_raw_parts(code_words.as_ptr() as *const u8, code_words.len() * 4)
    };
    img[text_off..text_off + code_bytes_slice.len()].copy_from_slice(code_bytes_slice);

    // Emit 3-word ARM64 stubs (`adrp x16, got_page; ldr x16, [x16, #off]; br x16`)
    for i in 0..n_imports {
        let stub_file_off = stubs_off + i * 12;
        let stub_pc = TEXT_VMADDR + stub_file_off as u64;
        let got_va = data_const_vmaddr + (i * 8) as u64;
        let page_delta = (((got_va & !0xfff) as i64) - ((stub_pc & !0xfff) as i64)) >> 12;
        let page_off = (got_va & 0xfff) as u32;
        put_u32_le(img, stub_file_off, enc_adrp(16, page_delta as i32));
        put_u32_le(img, stub_file_off + 4, enc_ldr_uoff(16, 16, page_off));
        put_u32_le(img, stub_file_off + 8, enc_br(16));

        // Write `dyld_chained_ptr_64_bind` into __got[i]
        let next_stride: u64 = if i + 1 < n_imports { 2 } else { 0 }; // 2 * 4 = 8 bytes
        let bind_word: u64 = (1u64 << 63) | (next_stride << 51) | (i as u64);
        put_u64_le(img, data_const_off + i * 8, bind_word);
    }

    if !imports.rodata.is_empty() {
        img[rodata_off..rodata_off + imports.rodata.len()].copy_from_slice(&imports.rodata);
    }
    img[fixups_off..fixups_off + fixups.len()].copy_from_slice(&fixups);
    img[exports_off..exports_off + exports_trie.len()].copy_from_slice(&exports_trie);

    let layout_ms = t0.elapsed().as_secs_f64() * 1000.0;

    // ── Ad-hoc SHA-256 `LC_CODE_SIGNATURE` ──
    let t_sign = Instant::now();
    put_u32_be(img, codesig_off, CSMAGIC_EMBEDDED_SIGNATURE);
    put_u32_be(img, codesig_off + 4, superblob_len as u32);
    put_u32_be(img, codesig_off + 8, 1);
    put_u32_be(img, codesig_off + 12, CSSLOT_CODEDIRECTORY);
    put_u32_be(img, codesig_off + 16, 20);
    let cd = codesig_off + 20;
    put_u32_be(img, cd, CSMAGIC_CODEDIRECTORY);
    put_u32_be(img, cd + 4, cd_len as u32);
    put_u32_be(img, cd + 8, 0x0002_0400);
    put_u32_be(img, cd + 12, CS_ADHOC | CS_LINKER_SIGNED);
    put_u32_be(img, cd + 16, cd_hash_off as u32);
    put_u32_be(img, cd + 20, cd_ident_off as u32);
    put_u32_be(img, cd + 24, 0);
    put_u32_be(img, cd + 28, n_code_slots as u32);
    put_u32_be(img, cd + 32, codesig_off as u32);
    img[cd + 36] = 32;
    img[cd + 37] = 2;
    img[cd + 38] = 0;
    img[cd + 39] = 12;
    put_u64_be(img, cd + 64, 0);
    put_u64_be(img, cd + 72, text_seg_size as u64);
    put_u64_be(img, cd + 80, CS_EXECSEG_MAIN_BINARY);
    img[cd + cd_ident_off..cd + cd_ident_off + ident_bytes.len()].copy_from_slice(ident_bytes);
    img[cd + cd_ident_off + ident_bytes.len()] = 0;

    let h_base = cd + cd_hash_off;
    for slot in 0..n_code_slots {
        let p_start = slot * CS_PAGE_SIZE;
        let p_end = (p_start + CS_PAGE_SIZE).min(codesig_off);
        let digest = sha256_hardware(&img[p_start..p_end]);
        img[h_base + slot * 32..h_base + (slot + 1) * 32].copy_from_slice(&digest);
    }
    let sign_ms = t_sign.elapsed().as_secs_f64() * 1000.0;

    (
        MachoImage { slab, len: total_file_size },
        MachoEmitStats {
            total_bytes: total_file_size,
            code_bytes: code_words.len() * 4 + stub_words_len * 4,
            num_cs_pages: n_code_slots,
            layout_ms,
            sign_ms,
            write_ms: 0.0,
        },
    )
}

/// Build a COMPLETE, self-contained, PIE-clean, kernel-executable Apple Silicon ARM64 Mach-O
/// executable from a compiled `CodeSlab` + `.rodata` pool!
///
/// Includes:
/// - `_start` saving `(argc, argv)` into `__DATA`, invoking `main`, and calling `_exit(x0)`
/// - Full built-in AArch64 runtime (`rt_emit.rs`: Perceus heap, `ByteBuf`, FNV-1a, POSIX file I/O,
///   `argc`/`argv`, Apple `CC_SHA256`, monotonic timer, `pthread` worker pool)
/// - `LC_DYLD_CHAINED_FIXUPS` dynamic binding to `/usr/lib/libSystem.B.dylib` ONLY (zero extra `.dylib`s!)
/// - Parallel hardware `CC_SHA256` ad-hoc `LC_CODE_SIGNATURE`
pub fn build_standalone_macho_arm64(
    code: &CodeSlab,
    rodata: &[u8],
    entry_fn_word_offset: u32,
    ident: &str,
) -> (MachoImage, MachoEmitStats) {
    build_standalone_macho_arm64_with_dylibs(code, rodata, entry_fn_word_offset, ident, &[])
}

pub fn build_standalone_macho_arm64_with_dylibs(
    code: &CodeSlab,
    rodata: &[u8],
    entry_fn_word_offset: u32,
    ident: &str,
    extra_dylibs: &[String],
) -> (MachoImage, MachoEmitStats) {
    let t0 = Instant::now();
    let mut imports = DynamicImportTable::with_default_libc();
    for dylib in extra_dylibs {
        if !imports.libs.iter().any(|l| l == dylib) {
            imports.libs.push(dylib.clone());
        }
    }
    imports.rodata = rodata.to_vec();
    let exit_sym = imports.add_import("exit", 1);
    let arenas = code.relocs.iter().any(|r| r.kind == RELOC_BL26_RT &&
        (crate::runtime_abi::RT_ARENA_NEW as u32..=crate::runtime_abi::RT_ARENA_LEAVE as u32).contains(&r.target_id));
    let rt = crate::rt_emit::emit_aarch64_runtime(&mut imports, arenas);
    // Word-ABI imports can branch straight to the same dylib stubs used
    // by the runtime. No extra copy of the I/O implementation is needed.
    let mut system_stubs = [u32::MAX; RT_COUNT];
    for r in &code.relocs {
        if r.kind == RELOC_BL26_RT {
            let id = r.target_id as usize;
            if let Some(call) = crate::runtime_abi::system_call(id) {
                if system_stubs[id] == u32::MAX {
                    system_stubs[id] = imports.add_import(call.name, 1);
                }
            }
        }
    }

    // ── Assemble combined `__text`: [_start (16 words)] + [user code] + [runtime] ──
    const START_WORDS: usize = 16;
    let user_base = START_WORDS;
    let mut text_words = Vec::with_capacity(START_WORDS + code.words.len() + rt.words.len() + 8);
    let mut extra_relocs: Vec<CodeReloc> = Vec::with_capacity(rt.relocs.len() + 4);

    // `_start`:
    //   adrp x9, __DATA; add x9, x9, #0
    //   str x0, [x9, #0]   ; g_argc = argc
    //   str x1, [x9, #8]   ; g_argv = argv
    //   bl <entry_fn>
    //   bl <_exit stub>
    //   ret
    text_words.push(enc_adrp(9, 0));
    text_words.push(enc_add_imm(9, 9, 0));
    extra_relocs.push(CodeReloc {
        word_idx: 0,
        target_id: crate::rt_emit::DATA_OFF_ARGC,
        kind: RELOC_DATA_ADRP_ADD,
    });
    text_words.push(enc_str_uoff(0, 9, 0));
    text_words.push(enc_str_uoff(1, 9, 8));
    if arenas {
        // Initialize TLS once before the program can create workers.
        text_words.push(enc_add_imm(0, 9, crate::rt_emit::DATA_OFF_ARENA_KEY));
        text_words.push(enc_movz(1, 0, 0));
        extra_relocs.push(CodeReloc {
            word_idx: text_words.len() as u32,
            target_id: imports.add_import("pthread_key_create", 1),
            kind: RELOC_BL26_EXTERN,
        });
        text_words.push(enc_bl(0));
        text_words.push(enc_cbz(0, 2));
        text_words.push(0xd420_0000); // brk
        extra_relocs.push(CodeReloc {
            word_idx: text_words.len() as u32,
            target_id: crate::rt_emit::DATA_OFF_ARGC,
            kind: RELOC_DATA_ADRP_ADD,
        });
        text_words.push(enc_adrp(9, 0));
        text_words.push(enc_add_imm(9, 9, 0));
        text_words.push(enc_ldr_uoff(0, 9, 0));
        text_words.push(enc_ldr_uoff(1, 9, 8));
    }
    let call_main_w = text_words.len();
    let main_delta = ((user_base as i64 + entry_fn_word_offset as i64) - call_main_w as i64) as i32;
    text_words.push(enc_bl(main_delta));
    let call_exit_w = text_words.len() as u32;
    text_words.push(enc_bl(0));
    extra_relocs.push(CodeReloc {
        word_idx: call_exit_w,
        target_id: exit_sym,
        kind: RELOC_BL26_EXTERN,
    });
    text_words.push(enc_ret());
    assert!(text_words.len() <= START_WORDS);
    while text_words.len() < START_WORDS {
        text_words.push(enc_nop());
    }

    text_words.extend_from_slice(&code.words);
    while (text_words.len() & 3) != 0 {
        text_words.push(enc_nop());
    }
    let rt_base = text_words.len();
    text_words.extend_from_slice(&rt.words);
    while (text_words.len() & 3) != 0 {
        text_words.push(enc_nop());
    }

    // ── Compute exact 5-segment Mach-O layout ──
    // Seg 0: __PAGEZERO
    // Seg 1: __TEXT (__text, __stubs, __const)
    // Seg 2: __DATA_CONST (__got) — bound via LC_DYLD_CHAINED_FIXUPS
    // Seg 3: __DATA (__data) — writable 16 KiB page for g_argc / g_argv
    // Seg 4: __LINKEDIT (fixups, exports, codesig)
    let n_imports = imports.imports.len();
    let n_libs = imports.libs.len();
    let stub_words_len = n_imports * 3;

    let seg_pagezero_sz = 72usize;
    let seg_text_sz = 72 + 80 * 3;
    let seg_data_const_sz = 72 + 80;
    let seg_data_sz = 72 + 80;
    let seg_linkedit_sz = 72usize;
    let lc_fixups_sz = 16usize;
    let lc_exports_sz = 16usize;
    let lc_dylinker_path = b"/usr/lib/dyld\0";
    let lc_dylinker_sz = align_up(12 + lc_dylinker_path.len(), 8);
    let lc_build_sz = 24usize;
    let lc_main_sz = 24usize;
    let mut lc_dylibs_sz = 0usize;
    for lib in &imports.libs {
        lc_dylibs_sz += align_up(24 + lib.len() + 1, 8);
    }
    let lc_codesig_sz = 16usize;

    let ncmds = (11 + n_libs) as u32;
    let sizeofcmds = (seg_pagezero_sz
        + seg_text_sz
        + seg_data_const_sz
        + seg_data_sz
        + seg_linkedit_sz
        + lc_fixups_sz
        + lc_exports_sz
        + lc_dylinker_sz
        + lc_build_sz
        + lc_main_sz
        + lc_dylibs_sz
        + lc_codesig_sz) as u32;

    let text_off = align_up(32 + sizeofcmds as usize, 16);
    let stubs_off = text_off + text_words.len() * 4;
    let rodata_off = align_up(stubs_off + stub_words_len * 4, 8);
    let text_seg_size = align_up(rodata_off + imports.rodata.len().max(8), PAGE_SIZE);

    let data_const_off = text_seg_size;
    let data_const_vmaddr = TEXT_VMADDR + data_const_off as u64;
    let got_size = (n_imports * 8).max(8);
    let data_const_seg_size = PAGE_SIZE;

    let data_off = data_const_off + data_const_seg_size;
    let data_vmaddr = TEXT_VMADDR + data_off as u64;
    let data_seg_size = PAGE_SIZE;

    // ── Patch ALL relocations in `text_words` now that exact VM addresses are known! ──
    let stubs_word_from_text = text_words.len(); // stubs immediately follow text_words!
    // Build def_id -> word_offset map only if needed for >1 MiB FN_ADRP_ADD
    let has_far_fn = code.relocs.iter().any(|r| r.kind == RELOC_FN_ADRP_ADD);
    let mut def_to_word: Vec<u32> = Vec::new();
    if has_far_fn {
        let max_def = code.fns.iter().map(|f| f.def_id as usize).max().unwrap_or(0) + 1;
        def_to_word.resize(max_def, u32::MAX);
        for f in &code.fns {
            def_to_word[f.def_id as usize] = f.word_offset;
        }
    }

    for r in &code.relocs {
        let w = user_base + r.word_idx as usize;
        match r.kind {
            RELOC_BL26_RT => {
                if (r.target_id as usize) < RT_COUNT {
                    let roff = rt.rt_offsets[r.target_id as usize];
                    let stub = system_stubs[r.target_id as usize];
                    if stub != u32::MAX {
                        let tgt = stubs_word_from_text + stub as usize * 3;
                        text_words[w] = enc_bl((tgt as i64 - w as i64) as i32);
                    } else if roff != u32::MAX {
                        let tgt = (rt_base + roff as usize) as i64;
                        let delta = (tgt - w as i64) as i32;
                        text_words[w] = enc_bl(delta);
                    }
                }
            }
            RELOC_RODATA_ADRP_ADD => {
                let pc = TEXT_VMADDR + (text_off + w * 4) as u64;
                let tgt_va = TEXT_VMADDR + (rodata_off + r.target_id as usize) as u64;
                let page_delta = (((tgt_va & !0xfff) as i64) - ((pc & !0xfff) as i64)) >> 12;
                let page_off = (tgt_va & 0xfff) as u32;
                let rd = text_words[w] & 31;
                text_words[w] = enc_adrp(rd, page_delta as i32);
                text_words[w + 1] = enc_add_imm(rd, rd, page_off);
            }
            RELOC_FN_ADRP_ADD => {
                // If already patched to `adr` within ±1 MiB, keep it; otherwise patch `adrp + add`!
                if (r.target_id as usize) < def_to_word.len() {
                    let tw = def_to_word[r.target_id as usize];
                    if tw != u32::MAX {
                        let tgt_w = user_base + tw as usize;
                        let pc = TEXT_VMADDR + (text_off + w * 4) as u64;
                        let tgt_va = TEXT_VMADDR + (text_off + tgt_w * 4) as u64;
                        let page_delta = (((tgt_va & !0xfff) as i64) - ((pc & !0xfff) as i64)) >> 12;
                        let page_off = (tgt_va & 0xfff) as u32;
                        let rd = text_words[w + 1] & 31;
                        text_words[w] = enc_adrp(rd, page_delta as i32);
                        text_words[w + 1] = enc_add_imm(rd, rd, page_off);
                    }
                }
            }
            _ => {}
        }
    }

    for r in &rt.relocs {
        let w = rt_base + r.word_idx as usize;
        match r.kind {
            RELOC_BL26_EXTERN => {
                let tgt = (stubs_word_from_text + (r.target_id as usize) * 3) as i64;
                let delta = (tgt - w as i64) as i32;
                text_words[w] = enc_bl(delta);
            }
            RELOC_DATA_ADRP_ADD => {
                let pc = TEXT_VMADDR + (text_off + w * 4) as u64;
                let tgt_va = data_vmaddr + r.target_id as u64;
                let page_delta = (((tgt_va & !0xfff) as i64) - ((pc & !0xfff) as i64)) >> 12;
                let page_off = (tgt_va & 0xfff) as u32;
                let rd = text_words[w] & 31;
                text_words[w] = enc_adrp(rd, page_delta as i32);
                text_words[w + 1] = enc_add_imm(rd, rd, page_off);
            }
            _ => {}
        }
    }

    for r in &extra_relocs {
        let w = r.word_idx as usize;
        match r.kind {
            RELOC_BL26_EXTERN => {
                let tgt = (stubs_word_from_text + (r.target_id as usize) * 3) as i64;
                let delta = (tgt - w as i64) as i32;
                text_words[w] = enc_bl(delta);
            }
            RELOC_DATA_ADRP_ADD => {
                let pc = TEXT_VMADDR + (text_off + w * 4) as u64;
                let tgt_va = data_vmaddr + r.target_id as u64;
                let page_delta = (((tgt_va & !0xfff) as i64) - ((pc & !0xfff) as i64)) >> 12;
                let page_off = (tgt_va & 0xfff) as u32;
                let rd = text_words[w] & 31;
                text_words[w] = enc_adrp(rd, page_delta as i32);
                text_words[w + 1] = enc_add_imm(rd, rd, page_off);
            }
            _ => {}
        }
    }

    // ── Build `LC_DYLD_CHAINED_FIXUPS` (5 segments: __PAGEZERO, __TEXT, __DATA_CONST, __DATA, __LINKEDIT) ──
    let mut fixups = Vec::with_capacity(256 + n_imports * 32);
    fixups.resize(32, 0u8);
    let starts_offset = 32u32;
    let seg_starts_rel = 4 + 5 * 4; // seg_count(4) + 5 offsets(20) = 24
    fixups.extend_from_slice(&5u32.to_le_bytes()); // seg_count = 5
    fixups.extend_from_slice(&0u32.to_le_bytes()); // 0: __PAGEZERO
    fixups.extend_from_slice(&0u32.to_le_bytes()); // 1: __TEXT
    fixups.extend_from_slice(&(seg_starts_rel as u32).to_le_bytes()); // 2: __DATA_CONST
    fixups.extend_from_slice(&0u32.to_le_bytes()); // 3: __DATA
    fixups.extend_from_slice(&0u32.to_le_bytes()); // 4: __LINKEDIT

    fixups.extend_from_slice(&24u32.to_le_bytes());
    fixups.extend_from_slice(&(PAGE_SIZE as u16).to_le_bytes());
    fixups.extend_from_slice(&2u16.to_le_bytes()); // DYLD_CHAINED_PTR_64
    fixups.extend_from_slice(&(data_const_off as u64).to_le_bytes());
    fixups.extend_from_slice(&0u32.to_le_bytes());
    let page_count: u16 = if n_imports > 0 { 1 } else { 0 };
    fixups.extend_from_slice(&page_count.to_le_bytes());
    fixups.extend_from_slice(&0u16.to_le_bytes());
    while (fixups.len() & 3) != 0 {
        fixups.push(0);
    }
    let imports_offset = fixups.len() as u32;

    let mut sym_pool = vec![0u8];
    for im in &imports.imports {
        let name_off = sym_pool.len() as u32;
        sym_pool.push(b'_');
        sym_pool.extend_from_slice(im.c_name.as_bytes());
        sym_pool.push(0);
        let entry: u32 = ((name_off & 0x7f_ffff) << 9) | ((im.lib_ordinal as u32) & 0xff);
        fixups.extend_from_slice(&entry.to_le_bytes());
    }
    let symbols_offset = fixups.len() as u32;
    fixups.extend_from_slice(&sym_pool);
    while (fixups.len() & 7) != 0 {
        fixups.push(0);
    }
    put_u32_le(&mut fixups, 0, 0);
    put_u32_le(&mut fixups, 4, starts_offset);
    put_u32_le(&mut fixups, 8, imports_offset);
    put_u32_le(&mut fixups, 12, symbols_offset);
    put_u32_le(&mut fixups, 16, n_imports as u32);
    put_u32_le(&mut fixups, 20, 1);
    put_u32_le(&mut fixups, 24, 0);

    let exports_trie = [0u8; 8];
    let linkedit_off = data_off + data_seg_size;
    let linkedit_vmaddr = TEXT_VMADDR + linkedit_off as u64;
    let fixups_off = linkedit_off;
    let exports_off = fixups_off + fixups.len();
    let codesig_off = align_up(exports_off + exports_trie.len(), 16);

    let ident_bytes = ident.as_bytes();
    let n_code_slots = (codesig_off + CS_PAGE_SIZE - 1) / CS_PAGE_SIZE;
    let cd_ident_off: usize = 88;
    let cd_hash_off = cd_ident_off + ident_bytes.len() + 1;
    let cd_len = cd_hash_off + n_code_slots * 32;
    let superblob_len = 12 + 8 + cd_len;
    let total_file_size = align_up(codesig_off + superblob_len, 16);
    let linkedit_file_size = total_file_size - linkedit_off;
    let linkedit_vm_size = align_up(linkedit_file_size, PAGE_SIZE);

    let mut slab = crate::slab::MmapSlab::alloc_zeroed_pages(total_file_size)
        .expect("mmap standalone Mach-O");
    let img = unsafe { std::slice::from_raw_parts_mut(slab.as_mut_ptr(), total_file_size) };

    // ── mach_header_64 ──
    put_u32_le(img, 0, MH_MAGIC_64);
    put_u32_le(img, 4, CPU_TYPE_ARM64);
    put_u32_le(img, 8, 0);
    put_u32_le(img, 12, MH_EXECUTE);
    put_u32_le(img, 16, ncmds);
    put_u32_le(img, 20, sizeofcmds);
    put_u32_le(img, 24, MH_NOUNDEFS | MH_DYLDLINK | MH_TWOLEVEL | MH_PIE);
    put_u32_le(img, 28, 0);

    let mut cur = 32usize;

    // 1. __PAGEZERO
    put_u32_le(img, cur, LC_SEGMENT_64);
    put_u32_le(img, cur + 4, seg_pagezero_sz as u32);
    put_fixed_str16(img, cur + 8, b"__PAGEZERO");
    put_u64_le(img, cur + 24, 0);
    put_u64_le(img, cur + 32, TEXT_VMADDR);
    cur += seg_pagezero_sz;

    // 2. __TEXT (__text, __stubs, __const)
    put_u32_le(img, cur, LC_SEGMENT_64);
    put_u32_le(img, cur + 4, seg_text_sz as u32);
    put_fixed_str16(img, cur + 8, b"__TEXT");
    put_u64_le(img, cur + 24, TEXT_VMADDR);
    put_u64_le(img, cur + 32, text_seg_size as u64);
    put_u64_le(img, cur + 40, 0);
    put_u64_le(img, cur + 48, text_seg_size as u64);
    put_u32_le(img, cur + 56, VM_PROT_READ | VM_PROT_EXEC);
    put_u32_le(img, cur + 60, VM_PROT_READ | VM_PROT_EXEC);
    put_u32_le(img, cur + 64, 3);
    let mut s = cur + 72;
    put_fixed_str16(img, s, b"__text");
    put_fixed_str16(img, s + 16, b"__TEXT");
    put_u64_le(img, s + 32, TEXT_VMADDR + text_off as u64);
    put_u64_le(img, s + 40, (text_words.len() * 4) as u64);
    put_u32_le(img, s + 48, text_off as u32);
    put_u32_le(img, s + 52, 2);
    put_u32_le(img, s + 64, S_ATTR_PURE_INSTRUCTIONS | S_ATTR_SOME_INSTRUCTIONS);
    s += 80;
    put_fixed_str16(img, s, b"__stubs");
    put_fixed_str16(img, s + 16, b"__TEXT");
    put_u64_le(img, s + 32, TEXT_VMADDR + stubs_off as u64);
    put_u64_le(img, s + 40, (stub_words_len * 4) as u64);
    put_u32_le(img, s + 48, stubs_off as u32);
    put_u32_le(img, s + 52, 2);
    put_u32_le(img, s + 64, S_SYMBOL_STUBS | S_ATTR_PURE_INSTRUCTIONS | S_ATTR_SOME_INSTRUCTIONS);
    put_u32_le(img, s + 72, 12);
    s += 80;
    put_fixed_str16(img, s, b"__const");
    put_fixed_str16(img, s + 16, b"__TEXT");
    put_u64_le(img, s + 32, TEXT_VMADDR + rodata_off as u64);
    put_u64_le(img, s + 40, imports.rodata.len() as u64);
    put_u32_le(img, s + 48, rodata_off as u32);
    put_u32_le(img, s + 52, 3);
    cur += seg_text_sz;

    // 3. __DATA_CONST (__got)
    put_u32_le(img, cur, LC_SEGMENT_64);
    put_u32_le(img, cur + 4, seg_data_const_sz as u32);
    put_fixed_str16(img, cur + 8, b"__DATA_CONST");
    put_u64_le(img, cur + 24, data_const_vmaddr);
    put_u64_le(img, cur + 32, data_const_seg_size as u64);
    put_u64_le(img, cur + 40, data_const_off as u64);
    put_u64_le(img, cur + 48, data_const_seg_size as u64);
    put_u32_le(img, cur + 56, VM_PROT_READ | VM_PROT_WRITE);
    put_u32_le(img, cur + 60, VM_PROT_READ | VM_PROT_WRITE);
    put_u32_le(img, cur + 64, 1);
    put_u32_le(img, cur + 68, SG_READ_ONLY);
    let gs = cur + 72;
    put_fixed_str16(img, gs, b"__got");
    put_fixed_str16(img, gs + 16, b"__DATA_CONST");
    put_u64_le(img, gs + 32, data_const_vmaddr);
    put_u64_le(img, gs + 40, got_size as u64);
    put_u32_le(img, gs + 48, data_const_off as u32);
    put_u32_le(img, gs + 52, 3);
    put_u32_le(img, gs + 64, S_NON_LAZY_SYMBOL_POINTERS);
    cur += seg_data_const_sz;

    // 4. __DATA (__data — writable globals for g_argc / g_argv)
    put_u32_le(img, cur, LC_SEGMENT_64);
    put_u32_le(img, cur + 4, seg_data_sz as u32);
    put_fixed_str16(img, cur + 8, b"__DATA");
    put_u64_le(img, cur + 24, data_vmaddr);
    put_u64_le(img, cur + 32, data_seg_size as u64);
    put_u64_le(img, cur + 40, data_off as u64);
    put_u64_le(img, cur + 48, data_seg_size as u64);
    put_u32_le(img, cur + 56, VM_PROT_READ | VM_PROT_WRITE);
    put_u32_le(img, cur + 60, VM_PROT_READ | VM_PROT_WRITE);
    put_u32_le(img, cur + 64, 1);
    let ds = cur + 72;
    put_fixed_str16(img, ds, b"__data");
    put_fixed_str16(img, ds + 16, b"__DATA");
    put_u64_le(img, ds + 32, data_vmaddr);
    put_u64_le(img, ds + 40, 64);
    put_u32_le(img, ds + 48, data_off as u32);
    put_u32_le(img, ds + 52, 3);
    cur += seg_data_sz;

    // 5. __LINKEDIT
    put_u32_le(img, cur, LC_SEGMENT_64);
    put_u32_le(img, cur + 4, seg_linkedit_sz as u32);
    put_fixed_str16(img, cur + 8, b"__LINKEDIT");
    put_u64_le(img, cur + 24, linkedit_vmaddr);
    put_u64_le(img, cur + 32, linkedit_vm_size as u64);
    put_u64_le(img, cur + 40, linkedit_off as u64);
    put_u64_le(img, cur + 48, linkedit_file_size as u64);
    put_u32_le(img, cur + 56, VM_PROT_READ);
    put_u32_le(img, cur + 60, VM_PROT_READ);
    cur += seg_linkedit_sz;

    // 6. LC_DYLD_CHAINED_FIXUPS
    put_u32_le(img, cur, LC_DYLD_CHAINED_FIXUPS);
    put_u32_le(img, cur + 4, lc_fixups_sz as u32);
    put_u32_le(img, cur + 8, fixups_off as u32);
    put_u32_le(img, cur + 12, fixups.len() as u32);
    cur += lc_fixups_sz;

    // 7. LC_DYLD_EXPORTS_TRIE
    put_u32_le(img, cur, LC_DYLD_EXPORTS_TRIE);
    put_u32_le(img, cur + 4, lc_exports_sz as u32);
    put_u32_le(img, cur + 8, exports_off as u32);
    put_u32_le(img, cur + 12, exports_trie.len() as u32);
    cur += lc_exports_sz;

    // 8. LC_LOAD_DYLINKER
    put_u32_le(img, cur, LC_LOAD_DYLINKER);
    put_u32_le(img, cur + 4, lc_dylinker_sz as u32);
    put_u32_le(img, cur + 8, 12);
    img[cur + 12..cur + 12 + lc_dylinker_path.len()].copy_from_slice(lc_dylinker_path);
    cur += lc_dylinker_sz;

    // 9. LC_BUILD_VERSION (macOS 14.0)
    put_u32_le(img, cur, LC_BUILD_VERSION);
    put_u32_le(img, cur + 4, lc_build_sz as u32);
    put_u32_le(img, cur + 8, 1);
    put_u32_le(img, cur + 12, 0x000e_0000);
    put_u32_le(img, cur + 16, 0x000e_0000);
    put_u32_le(img, cur + 20, 0);
    cur += lc_build_sz;

    // 10. LC_MAIN -> `_start` at `text_off`
    put_u32_le(img, cur, LC_MAIN);
    put_u32_le(img, cur + 4, lc_main_sz as u32);
    put_u64_le(img, cur + 8, text_off as u64);
    put_u64_le(img, cur + 16, 0);
    cur += lc_main_sz;

    // 11..: LC_LOAD_DYLIB
    for lib in &imports.libs {
        let cmd_sz = align_up(24 + lib.len() + 1, 8);
        put_u32_le(img, cur, LC_LOAD_DYLIB);
        put_u32_le(img, cur + 4, cmd_sz as u32);
        put_u32_le(img, cur + 8, 24);
        put_u32_le(img, cur + 12, 2);
        put_u32_le(img, cur + 16, 0x0001_0000);
        put_u32_le(img, cur + 20, 0x0001_0000);
        img[cur + 24..cur + 24 + lib.len()].copy_from_slice(lib.as_bytes());
        cur += cmd_sz;
    }

    // Last: LC_CODE_SIGNATURE
    put_u32_le(img, cur, LC_CODE_SIGNATURE);
    put_u32_le(img, cur + 4, lc_codesig_sz as u32);
    put_u32_le(img, cur + 8, codesig_off as u32);
    put_u32_le(img, cur + 12, superblob_len as u32);

    // ── Copy __text, emit __stubs, copy __const (.rodata), write __got + __LINKEDIT ──
    let code_bytes_slice = unsafe {
        std::slice::from_raw_parts(text_words.as_ptr() as *const u8, text_words.len() * 4)
    };
    img[text_off..text_off + code_bytes_slice.len()].copy_from_slice(code_bytes_slice);

    for i in 0..n_imports {
        let stub_file_off = stubs_off + i * 12;
        let stub_pc = TEXT_VMADDR + stub_file_off as u64;
        let got_va = data_const_vmaddr + (i * 8) as u64;
        let page_delta = (((got_va & !0xfff) as i64) - ((stub_pc & !0xfff) as i64)) >> 12;
        let page_off = (got_va & 0xfff) as u32;
        put_u32_le(img, stub_file_off, enc_adrp(16, page_delta as i32));
        put_u32_le(img, stub_file_off + 4, enc_ldr_uoff(16, 16, page_off));
        put_u32_le(img, stub_file_off + 8, enc_br(16));

        let next_stride: u64 = if i + 1 < n_imports { 2 } else { 0 };
        let bind_word: u64 = (1u64 << 63) | (next_stride << 51) | (i as u64);
        put_u64_le(img, data_const_off + i * 8, bind_word);
    }

    if !imports.rodata.is_empty() {
        img[rodata_off..rodata_off + imports.rodata.len()].copy_from_slice(&imports.rodata);
    }
    img[fixups_off..fixups_off + fixups.len()].copy_from_slice(&fixups);
    img[exports_off..exports_off + exports_trie.len()].copy_from_slice(&exports_trie);
    let layout_ms = t0.elapsed().as_secs_f64() * 1000.0;

    // ── Parallel hardware `CC_SHA256` `LC_CODE_SIGNATURE` ──
    let t_sign = Instant::now();
    put_u32_be(img, codesig_off, CSMAGIC_EMBEDDED_SIGNATURE);
    put_u32_be(img, codesig_off + 4, superblob_len as u32);
    put_u32_be(img, codesig_off + 8, 1);
    put_u32_be(img, codesig_off + 12, CSSLOT_CODEDIRECTORY);
    put_u32_be(img, codesig_off + 16, 20);
    let cd = codesig_off + 20;
    put_u32_be(img, cd, CSMAGIC_CODEDIRECTORY);
    put_u32_be(img, cd + 4, cd_len as u32);
    put_u32_be(img, cd + 8, 0x0002_0400);
    put_u32_be(img, cd + 12, CS_ADHOC | CS_LINKER_SIGNED);
    put_u32_be(img, cd + 16, cd_hash_off as u32);
    put_u32_be(img, cd + 20, cd_ident_off as u32);
    put_u32_be(img, cd + 24, 0);
    put_u32_be(img, cd + 28, n_code_slots as u32);
    put_u32_be(img, cd + 32, codesig_off as u32);
    img[cd + 36] = 32;
    img[cd + 37] = 2;
    img[cd + 38] = 0;
    img[cd + 39] = 12;
    put_u64_be(img, cd + 64, 0);
    put_u64_be(img, cd + 72, text_seg_size as u64);
    put_u64_be(img, cd + 80, CS_EXECSEG_MAIN_BINARY);
    img[cd + cd_ident_off..cd + cd_ident_off + ident_bytes.len()].copy_from_slice(ident_bytes);
    img[cd + cd_ident_off + ident_bytes.len()] = 0;

    let h_base = cd + cd_hash_off;
    let img_ptr = img.as_mut_ptr() as usize;
    (0..n_code_slots).into_par_iter().for_each(|slot| {
        let p_start = slot * CS_PAGE_SIZE;
        let p_end = (p_start + CS_PAGE_SIZE).min(codesig_off);
        unsafe {
            let page = std::slice::from_raw_parts((img_ptr as *const u8).add(p_start), p_end - p_start);
            let digest = sha256_hardware(page);
            std::ptr::copy_nonoverlapping(
                digest.as_ptr(),
                (img_ptr as *mut u8).add(h_base + slot * 32),
                32,
            );
        }
    });
    let sign_ms = t_sign.elapsed().as_secs_f64() * 1000.0;

    (
        MachoImage { slab, len: total_file_size },
        MachoEmitStats {
            total_bytes: total_file_size,
            code_bytes: text_words.len() * 4 + stub_words_len * 4,
            num_cs_pages: n_code_slots,
            layout_ms,
            sign_ms,
            write_ms: 0.0,
        },
    )
}

/// Write an already-built `MachoImage` atomically with `0o755` permissions.
pub fn write_macho_image(img: &MachoImage, mut stats: MachoEmitStats, out_path: &Path) -> Result<MachoEmitStats, String> {
    let t_w = Instant::now();
    let tmp_path = out_path.with_extension("stage4.dyn.tmp");
    let _ = fs::remove_file(&tmp_path);
    {
        let mut f = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&tmp_path)
            .map_err(|e| format!("create {}: {e}", tmp_path.display()))?;
        f.write_all(img.as_slice())
            .map_err(|e| format!("write {}: {e}", tmp_path.display()))?;
        let mut perms = f.metadata().map_err(|e| e.to_string())?.permissions();
        perms.set_mode(0o755);
        f.set_permissions(perms).map_err(|e| e.to_string())?;
    }
    fs::rename(&tmp_path, out_path)
        .map_err(|e| format!("rename {} -> {}: {e}", tmp_path.display(), out_path.display()))?;
    stats.write_ms = t_w.elapsed().as_secs_f64() * 1000.0;
    Ok(stats)
}

/// Incremental APFS `clonefile(2)` writer for `MachoImage`:
/// - If `out_path` already matches `img` byte-for-byte, skips writing completely.
/// - If `out_path` exists on macOS with identical length, performs an APFS `clonefile(2)`
///   copy-on-write clone to a fresh inode (avoiding macOS stale code-signature caches)
///   and overwrites ONLY the dirty 4 KiB pages before atomic `rename`.
/// - Otherwise falls back to fresh atomic `write_macho_image`.
pub fn write_macho_image_incremental(
    img: &MachoImage,
    mut stats: MachoEmitStats,
    out_path: &Path,
) -> Result<(MachoEmitStats, usize, bool), String> {
    let t_w = Instant::now();
    let new_bytes = img.as_slice();
    if let Ok(prev_bytes) = fs::read(out_path) {
        if prev_bytes == new_bytes {
            stats.write_ms = t_w.elapsed().as_secs_f64() * 1000.0;
            return Ok((stats, 0, true));
        }
        #[cfg(target_os = "macos")]
        if prev_bytes.len() == new_bytes.len() {
            let tmp_path = out_path.with_extension("stage4.clone.tmp");
            let _ = fs::remove_file(&tmp_path);
            let c_src = CString::new(out_path.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
            let c_dst = CString::new(tmp_path.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
            if unsafe { clonefile(c_src.as_ptr(), c_dst.as_ptr(), 0) } == 0 {
                use std::io::{Seek, SeekFrom};
                let mut dirty_pages = 0usize;
                if let Ok(mut f) = OpenOptions::new().write(true).open(&tmp_path) {
                    let mut off = 0usize;
                    let mut ok = true;
                    while off < new_bytes.len() {
                        let end = (off + CS_PAGE_SIZE).min(new_bytes.len());
                        if prev_bytes[off..end] != new_bytes[off..end] {
                            dirty_pages += 1;
                            if f.seek(SeekFrom::Start(off as u64)).is_err()
                                || f.write_all(&new_bytes[off..end]).is_err()
                            {
                                ok = false;
                                break;
                            }
                        }
                        off = end;
                    }
                    if ok && fs::rename(&tmp_path, out_path).is_ok() {
                        stats.write_ms = t_w.elapsed().as_secs_f64() * 1000.0;
                        return Ok((stats, dirty_pages, true));
                    }
                }
                let _ = fs::remove_file(&tmp_path);
            }
        }
    }
    let st = write_macho_image(img, stats, out_path)?;
    let total_pages = (new_bytes.len() + CS_PAGE_SIZE - 1) / CS_PAGE_SIZE;
    Ok((st, total_pages, false))
}

/// Write signed Mach-O binary atomically (fresh inode via temp + rename so macOS never
/// hits a stale kernel code-signature page cache!) with `0o755` executable permissions.
pub fn write_macho_executable(
    code: &CodeSlab,
    entry_fn_word_offset: Option<u32>,
    out_path: &Path,
    ident: &str,
) -> Result<MachoEmitStats, String> {
    let (img, mut stats) = build_macho_arm64_image(&code.words, entry_fn_word_offset, ident);
    let t_w = Instant::now();
    let tmp_path = out_path.with_extension("stage4.tmp");
    let _ = fs::remove_file(&tmp_path);
    {
        let mut f = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&tmp_path)
            .map_err(|e| format!("create {}: {e}", tmp_path.display()))?;
        f.write_all(img.as_slice())
            .map_err(|e| format!("write {}: {e}", tmp_path.display()))?;
        let mut perms = f.metadata().map_err(|e| e.to_string())?.permissions();
        perms.set_mode(0o755);
        f.set_permissions(perms).map_err(|e| e.to_string())?;
    }
    fs::rename(&tmp_path, out_path)
        .map_err(|e| format!("rename {} -> {}: {e}", tmp_path.display(), out_path.display()))?;
    stats.write_ms = t_w.elapsed().as_secs_f64() * 1000.0;
    Ok(stats)
}

/// Zig-style APFS `clonefile(2)` incremental binary patcher:
/// Clones `prev_path` in microseconds (new inode -> fresh macOS code-signature cache!),
/// overwrites ONLY the dirty code range at `code_file_off`, re-hashes ONLY the dirty 4 KiB
/// pages in `LC_CODE_SIGNATURE`, and atomically replaces `out_path`!
#[cfg(target_os = "macos")]
pub fn clonefile_patch_macho(
    prev_path: &Path,
    out_path: &Path,
    patch_file_off: usize,
    patch_bytes: &[u8],
    cd_hashes_file_off: usize,
    codesig_off: usize,
) -> Result<f64, String> {
    let t0 = Instant::now();
    let tmp_path = out_path.with_extension("stage4.clone.tmp");
    let _ = fs::remove_file(&tmp_path);
    let c_src = CString::new(prev_path.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
    let c_dst = CString::new(tmp_path.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
    let rc = unsafe { clonefile(c_src.as_ptr(), c_dst.as_ptr(), 0) };
    if rc != 0 {
        return Err(format!("clonefile failed: {}", std::io::Error::last_os_error()));
    }
    {
        use std::io::{Read, Seek, SeekFrom};
        let mut f = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&tmp_path)
            .map_err(|e| e.to_string())?;
        f.seek(SeekFrom::Start(patch_file_off as u64)).map_err(|e| e.to_string())?;
        f.write_all(patch_bytes).map_err(|e| e.to_string())?;

        // Re-hash ONLY the dirty 4 KiB pages!
        let first_page = patch_file_off / CS_PAGE_SIZE;
        let last_page = (patch_file_off + patch_bytes.len().saturating_sub(1)) / CS_PAGE_SIZE;
        let mut page_buf = [0u8; CS_PAGE_SIZE];
        for page in first_page..=last_page {
            let p_start = page * CS_PAGE_SIZE;
            let p_len = (p_start + CS_PAGE_SIZE).min(codesig_off) - p_start;
            f.seek(SeekFrom::Start(p_start as u64)).map_err(|e| e.to_string())?;
            f.read_exact(&mut page_buf[..p_len]).map_err(|e| e.to_string())?;
            let digest = sha256_hardware(&page_buf[..p_len]);
            f.seek(SeekFrom::Start((cd_hashes_file_off + page * 32) as u64))
                .map_err(|e| e.to_string())?;
            f.write_all(&digest).map_err(|e| e.to_string())?;
        }
    }
    fs::rename(&tmp_path, out_path).map_err(|e| e.to_string())?;
    Ok(t0.elapsed().as_secs_f64() * 1000.0)
}

/// Self-test: compile a tiny arithmetic Cinch expression to ARM64 words, run it via
/// BOTH in-process `MAP_JIT` AND a real standalone ad-hoc signed Mach-O executable on macOS!
#[cfg(target_os = "macos")]
pub fn verify_native_execution_smoke() -> Result<(i64, i32, f64, f64), String> {
    // Emit a real ARM64 function `fn(x0, x1) -> (x0 * 3 + x1) - 5` + wrapper `entry() -> fn(14, 5) == 42`!
    let mut words = Vec::new();
    // fn_entry at word 0: calls fn_calc(14, 5) -> returns 42
    emit_imm64(&mut words, 0, 14); // x0 = 14
    emit_imm64(&mut words, 1, 5);  // x1 = 5
    let bl_idx = words.len();
    words.push(enc_bl(0));         // patched below -> fn_calc
    words.push(enc_ret());
    // Wait: fn_entry calls `bl` so it clobbers x30! Use a proper frame or tail-branch `b fn_calc`!
    words.clear();
    // Real leaf-chained ARM64:
    // word 0: fn_entry(): x0 = 14, x1 = 5, b fn_calc (tail call!)
    emit_imm64(&mut words, 0, 14);
    emit_imm64(&mut words, 1, 5);
    let b_idx = words.len();
    words.push(0); // patched to `b fn_calc`
    while (words.len() & 3) != 0 {
        words.push(enc_nop());
    }
    let calc_off = words.len() as u32;
    words[b_idx] = crate::aarch64::enc_b((calc_off as i32) - (b_idx as i32));
    // fn_calc(x0, x1): x9 = 3; x10 = x0 * x9; x10 = x10 + x1; x9 = 5; x0 = x10 - x9; ret -> (14*3 + 5) - 5 = 42!
    emit_imm64(&mut words, 9, 3);
    words.push(crate::aarch64::enc_mul(10, 0, 9));
    words.push(crate::aarch64::enc_add_reg(10, 10, 1));
    emit_imm64(&mut words, 9, 5);
    words.push(crate::aarch64::enc_sub_reg(0, 10, 9));
    words.push(enc_ret());
    let _ = bl_idx;

    // 1. Test `MAP_JIT` execution directly in-process!
    let jit = JitSlab::from_words(&words)?;
    let jit_val = unsafe {
        let f_entry = jit.fn0_i64(0);
        let f_calc = jit.fn2_i64(calc_off);
        let v1 = f_entry();
        let v2 = f_calc(20, 7); // 20*3 + 7 - 5 = 62
        assert_eq!(v2, 62, "MAP_JIT fn2_i64 mismatch");
        v1
    };
    let _ = enc_mov_reg(0, 0);

    // 2. Test standalone Mach-O arm64 executable emitted in-process + executed by macOS kernel!
    let t_m = Instant::now();
    let code_slab = CodeSlab {
        words,
        fns: Vec::new(),
        relocs: Vec::new(),
        resolved_bl_count: 0,
        codegen_ms: 0.0,
        merge_reloc_ms: 0.0,
    };
    let tmp_bin = std::env::temp_dir().join("cinch-stage4-macho-smoke");
    let _stats = write_macho_executable(&code_slab, Some(0), &tmp_bin, "cinch-stage4-smoke")?;
    let macho_ms = t_m.elapsed().as_secs_f64() * 1000.0;

    let status = std::process::Command::new(&tmp_bin)
        .status()
        .map_err(|e| format!("exec {}: {e}", tmp_bin.display()))?;
    let _ = fs::remove_file(&tmp_bin);
    let exit_code = status.code().unwrap_or(-1);

    Ok((jit_val, exit_code, jit.load_ms, macho_ms))
}
