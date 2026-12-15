//! Phase 5A: Perceus Heap Runtime ABI (`libcinchruntime`-compatible), `.rodata`
//! String/Descriptor Slab, and In-Process Dynamic Import / JIT Symbol Resolver.
//!
//! Heap object layout (16-byte header directly preceding payload pointer `ptr`):
//!   `[ptr - 16]` : `rc: i64`   (starts at 1; incremented by `dup`, freed at 0 by `drop`)
//!   `[ptr -  8]` : `meta: u64` = `(kind << 56) | ((ptr_mask & 0xFFFF_FFFF) << 24) | (tag & 0x00FF_FFFF)`
//!   `[ptr +  0]` : `field[0]` (for closures: `fn_ptr`; for ADTs: field 0)
//!   `[ptr +  8]` : `field[1]` (for closures: `arity`;  for ADTs: field 1)
//!   `[ptr + 16]` : `field[2]` (for closures: `env[0]`; for ADTs: field 2)

use std::alloc::{alloc, dealloc, Layout};
use std::ffi::CString;
use std::sync::atomic::{AtomicI64, Ordering};

pub const BLOCK_KIND_CTOR: u8 = 1;
pub const BLOCK_KIND_CLOSURE: u8 = 2;
pub const BLOCK_KIND_DICT: u8 = 3;
pub const BLOCK_KIND_STRING: u8 = 4;

const HDR_BYTES: usize = 16;

/// Global live-block counter for strict zero-leak verification (`CINCH_LEAK_CHECK=1`).
static LIVE_BLOCKS: AtomicI64 = AtomicI64::new(0);

#[inline]
pub fn stage4_live_blocks() -> i64 {
    LIVE_BLOCKS.load(Ordering::SeqCst)
}

#[inline]
pub fn stage4_reset_live_blocks() {
    LIVE_BLOCKS.store(0, Ordering::SeqCst);
}

#[inline(always)]
fn pack_meta(kind: u8, nwords: u8, ptr_mask: u32, tag: u32) -> u64 {
    ((kind as u64) << 56)
        | ((nwords as u64) << 48)
        | (((ptr_mask as u64) & 0x00ff_ffff) << 24)
        | ((tag as u64) & 0x00ff_ffff)
}

#[inline(always)]
fn unpack_nwords(meta: u64) -> usize {
    ((meta >> 48) & 0xff) as usize
}

#[inline(always)]
fn unpack_ptr_mask(meta: u64) -> u32 {
    ((meta >> 24) & 0x00ff_ffff) as u32
}

#[inline(always)]
fn unpack_tag(meta: u64) -> u32 {
    (meta & 0x00ff_ffff) as u32
}

/// Allocate a Perceus-headered heap ADT constructor block (`rc = 1`, zeroed payload).
/// Exact `libcinchruntime` `cinch_alloc_ctor_tagged(size, tag, ptr_mask)` ABI!
#[unsafe(no_mangle)]
pub unsafe extern "C" fn stage4_alloc_ctor(size: i64, tag: i64, ptr_mask: i64) -> *mut u8 {
    let payload_bytes = (size.max(8) as usize + 7) & !7;
    let nwords = (payload_bytes / 8).min(255) as u8;
    let total = HDR_BYTES + payload_bytes;
    let layout = Layout::from_size_align_unchecked(total, 8);
    let raw = alloc(layout);
    if raw.is_null() {
        std::alloc::handle_alloc_error(layout);
    }
    *(raw as *mut i64) = 1; // rc = 1
    *(raw.add(8) as *mut u64) = pack_meta(BLOCK_KIND_CTOR, nwords, ptr_mask as u32, tag as u32);
    let payload = raw.add(HDR_BYTES);
    std::ptr::write_bytes(payload, 0, payload_bytes);
    LIVE_BLOCKS.fetch_add(1, Ordering::Relaxed);
    payload
}

/// Allocate a Perceus-headered closure or dictionary block (`[fn_ptr, arity, env...]`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn stage4_alloc_closure(fn_ptr: i64, arity: i64, env_words: i64, env_ptr_mask: i64) -> *mut u8 {
    let nenv = env_words.max(0) as usize;
    let total_words = (2 + nenv).min(255);
    let payload_bytes = total_words * 8;
    let total = HDR_BYTES + payload_bytes;
    let layout = Layout::from_size_align_unchecked(total, 8);
    let raw = alloc(layout);
    if raw.is_null() {
        std::alloc::handle_alloc_error(layout);
    }
    // Shift env_ptr_mask by 2 because slots 0 (`fn_ptr`) and 1 (`arity`) are raw scalars!
    let full_mask = ((env_ptr_mask as u32) << 2) & 0x00ff_ffff;
    *(raw as *mut i64) = 1;
    *(raw.add(8) as *mut u64) = pack_meta(BLOCK_KIND_CLOSURE, total_words as u8, full_mask, 0);
    let payload = raw.add(HDR_BYTES);
    *(payload as *mut i64) = fn_ptr;
    *(payload.add(8) as *mut i64) = arity;
    if nenv > 0 {
        std::ptr::write_bytes(payload.add(16), 0, nenv * 8);
    }
    LIVE_BLOCKS.fetch_add(1, Ordering::Relaxed);
    payload
}

/// Read constructor tag from a Perceus heap block payload pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn stage4_load_tag(ptr: *const u8) -> i64 {
    if (ptr as usize) < 4096 {
        // Small unboxed nullary enum tag!
        return ptr as i64;
    }
    let meta = *(ptr.sub(8) as *const u64);
    unpack_tag(meta) as i64
}

/// Perceus reference-count increment (`cinch_dup` ABI). Ignores unboxed small tags.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn stage4_rc_dup(ptr: *mut u8) {
    if (ptr as usize) < 4096 {
        return;
    }
    let rc_ptr = ptr.sub(HDR_BYTES) as *mut i64;
    let cur = *rc_ptr;
    if cur > 0 {
        *rc_ptr = cur + 1;
    }
}

/// Perceus reference-count decrement & recursive drop (`cinch_drop` ABI).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn stage4_rc_drop(ptr: *mut u8) {
    if (ptr as usize) < 4096 {
        return;
    }
    let raw = ptr.sub(HDR_BYTES);
    let rc_ptr = raw as *mut i64;
    let cur = *rc_ptr;
    if cur <= 0 {
        return;
    }
    if cur > 1 {
        *rc_ptr = cur - 1;
        return;
    }
    let meta = *(raw.add(8) as *const u64);
    let nwords = unpack_nwords(meta);
    let mask = unpack_ptr_mask(meta);
    for i in 0..nwords.min(24) {
        if (mask & (1u32 << i)) != 0 {
            let child = *(ptr.add(i * 8) as *const *mut u8);
            stage4_rc_drop(child);
        }
    }
    let total = HDR_BYTES + nwords * 8;
    let layout = Layout::from_size_align_unchecked(total, 8);
    dealloc(raw, layout);
    LIVE_BLOCKS.fetch_sub(1, Ordering::Relaxed);
}

// ═══════════════════════════════════════════════════════════════════════════
// Built-in Runtime & Dynamic Import Symbol Table + `.rodata` String Pool
// ═══════════════════════════════════════════════════════════════════════════

pub const RT_SYM_ALLOC_CTOR: u32 = 0;
pub const RT_SYM_ALLOC_CLOSURE: u32 = 1;
pub const RT_SYM_LOAD_TAG: u32 = 2;
pub const RT_SYM_RC_DUP: u32 = 3;
pub const RT_SYM_RC_DROP: u32 = 4;

#[derive(Clone, Debug)]
pub struct DynamicImport {
    pub sym_id: u32,
    /// Unmangled C symbol name (e.g. `"strlen"`, `"malloc"`, `"cinch_alloc_ctor_tagged"`).
    /// macOS Mach-O prefixes `_` automatically when emitting `LC_DYLD_CHAINED_FIXUPS`.
    pub c_name: String,
    /// 1-based dylib ordinal (1 = `libSystem.B.dylib` / `libc.so.6`, 2+ = user libraries).
    pub lib_ordinal: u16,
}

#[derive(Clone, Debug, Default)]
pub struct DynamicImportTable {
    pub libs: Vec<String>,
    pub imports: Vec<DynamicImport>,
    pub rodata: Vec<u8>,
}

impl DynamicImportTable {
    pub fn with_default_libc() -> Self {
        #[cfg(target_os = "macos")]
        let default_lib = "/usr/lib/libSystem.B.dylib".to_owned();
        #[cfg(not(target_os = "macos"))]
        let default_lib = "libc.so.6".to_owned();
        Self {
            libs: vec![default_lib],
            imports: Vec::new(),
            rodata: Vec::new(),
        }
    }

    pub fn add_lib(&mut self, path: &str) -> u16 {
        if let Some(pos) = self.libs.iter().position(|l| l == path) {
            return (pos + 1) as u16;
        }
        self.libs.push(path.to_owned());
        self.libs.len() as u16
    }

    pub fn add_import(&mut self, c_name: &str, lib_ordinal: u16) -> u32 {
        if let Some(existing) = self.imports.iter().find(|im| im.c_name == c_name) {
            return existing.sym_id;
        }
        let id = self.imports.len() as u32;
        self.imports.push(DynamicImport {
            sym_id: id,
            c_name: c_name.to_owned(),
            lib_ordinal,
        });
        id
    }

    /// Intern a NUL-terminated UTF-8 string into `.rodata` (8-byte aligned) and return its byte offset.
    pub fn intern_cstr(&mut self, bytes: &[u8]) -> u32 {
        while (self.rodata.len() & 7) != 0 {
            self.rodata.push(0);
        }
        let off = self.rodata.len() as u32;
        self.rodata.extend_from_slice(bytes);
        self.rodata.push(0);
        off
    }

    /// Resolve every imported symbol in-process for immediate JIT execution (`dlopen`/`dlsym`
    /// plus built-in Perceus Stage 4 runtime helpers).
    pub fn resolve_jit_got(&self) -> Result<Vec<u64>, String> {
        let mut got = Vec::with_capacity(self.imports.len());
        for im in &self.imports {
            let addr = match im.c_name.as_str() {
                "stage4_alloc_ctor" | "cinch_alloc_ctor_tagged" => {
                    stage4_alloc_ctor as *const () as u64
                }
                "stage4_alloc_closure" | "cinch_alloc_shaped" => {
                    stage4_alloc_closure as *const () as u64
                }
                "stage4_load_tag" => stage4_load_tag as *const () as u64,
                "stage4_rc_dup" | "cinch_dup" => stage4_rc_dup as *const () as u64,
                "stage4_rc_drop" | "cinch_drop" => stage4_rc_drop as *const () as u64,
                other => {
                    let cname = CString::new(other)
                        .map_err(|e| format!("invalid symbol {other}: {e}"))?;
                    let ptr = unsafe { libc::dlsym(libc::RTLD_DEFAULT, cname.as_ptr()) };
                    if ptr.is_null() {
                        return Err(format!("dlsym({other}) failed"));
                    }
                    ptr as u64
                }
            };
            got.push(addr);
        }
        Ok(got)
    }
}
