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

use crate::parser::fnv1a;

pub const RT_SYM_ALLOC_CTOR: u32 = 0;
pub const RT_SYM_ALLOC_CLOSURE: u32 = 1;
pub const RT_SYM_LOAD_TAG: u32 = 2;
pub const RT_SYM_RC_DUP: u32 = 3;
pub const RT_SYM_RC_DROP: u32 = 4;

// ── Built-in Stage 4 Runtime Helper IDs (`IR_CALL_RT`) ──────────────────────
// Emitted directly into standalone Mach-O / ELF64 binaries (`rt_emit.rs`) AND
// bound identically in-process for `MAP_JIT` execution!
pub const RT_ALLOC_CTOR: u16 = 0;      // (size_bytes, tag, ptr_mask) -> ptr
pub const RT_ALLOC_CLOSURE: u16 = 1;   // (fn_ptr, arity, env_words, mask) -> ptr
pub const RT_RC_DUP: u16 = 2;          // (ptr) -> 0
pub const RT_RC_DROP: u16 = 3;         // (ptr) -> 0
pub const RT_BUF_NEW: u16 = 4;         // (cap_bytes) -> buf_ptr
pub const RT_BUF_LEN: u16 = 5;         // (buf) -> u64
pub const RT_BUF_DATA: u16 = 6;        // (buf) -> raw_ptr
pub const RT_BUF_PUSH_U8: u16 = 7;     // (buf, val) -> buf
pub const RT_BUF_PUSH_U16: u16 = 8;    // (buf, val) -> buf
pub const RT_BUF_PUSH_U32: u16 = 9;    // (buf, val) -> buf
pub const RT_BUF_PUSH_U64: u16 = 10;   // (buf, val) -> buf
pub const RT_BUF_PUSH_U32_BE: u16 = 11;// (buf, val) -> buf
pub const RT_BUF_PUSH_U64_BE: u16 = 12;// (buf, val) -> buf
pub const RT_BUF_PUSH_ZEROS: u16 = 13; // (buf, count) -> buf
pub const RT_BUF_PUSH_BUF: u16 = 14;   // (dst, src, off, len) -> dst
pub const RT_BUF_GET_U8: u16 = 15;     // (buf, off) -> u64
pub const RT_BUF_GET_U32: u16 = 16;    // (buf, off) -> u64
pub const RT_BUF_GET_U64: u16 = 17;    // (buf, off) -> u64
pub const RT_BUF_SET_U8: u16 = 18;     // (buf, off, val) -> buf
pub const RT_BUF_SET_U32: u16 = 19;    // (buf, off, val) -> buf
pub const RT_BUF_SET_U64: u16 = 20;    // (buf, off, val) -> buf
pub const RT_BUF_SET_U32_BE: u16 = 21; // (buf, off, val) -> buf
pub const RT_BUF_FREE: u16 = 22;       // (buf) -> 0
pub const RT_BUF_EQ: u16 = 23;         // (a, b) -> bool (0/1)
pub const RT_BUF_SLICE_EQ: u16 = 24;   // (a, off, len, b) -> bool (0/1)
pub const RT_BUF_FNV1A: u16 = 25;      // (buf, off, len) -> u64
pub const RT_STR_TO_BUF: u16 = 26;     // (rodata_str) -> buf (zero-copy view)
pub const RT_BUF_PUSH_STR: u16 = 27;   // (buf, rodata_str) -> buf
pub const RT_CLI_ARGC: u16 = 28;       // () -> u64
pub const RT_CLI_ARGV: u16 = 29;       // (idx) -> buf
pub const RT_FS_READ_FILE: u16 = 30;   // (path_buf) -> buf (0 on error)
pub const RT_FS_WRITE_FILE: u16 = 31;  // (path_buf, data_buf) -> i64 (0=ok)
pub const RT_FS_WRITE_EXEC: u16 = 32;  // (path_buf, data_buf) -> i64 (0=ok, 0755 atomic)
pub const RT_IO_PRINT_BUF: u16 = 33;   // (buf) -> i64
pub const RT_IO_EPRINT_BUF: u16 = 34;  // (buf) -> i64
pub const RT_IO_PRINT_INT: u16 = 35;   // (val) -> i64
pub const RT_SHA256_PAGE: u16 = 36;    // (src_buf, off, len, dst_buf, dst_off) -> i64
pub const RT_TIME_NOW_NS: u16 = 37;    // () -> u64
pub const RT_PAR_FOR: u16 = 38;        // (n_threads, fn_ptr, ctx_ptr) -> i64
pub const RT_SYS_EXIT: u16 = 39;       // (code) -> noreturn
pub const RT_BUF_SET_LEN: u16 = 40;    // (buf, new_len) -> buf
pub const RT_BUF_RESIZE_ZERO: u16 = 41;// (buf, new_len) -> buf
pub const RT_TRAP: u16 = 42; // emitted inline on both targets
pub const RT_MEMMOVE: u16 = 43; // (dst_ptr, src_ptr, len) -> dst_ptr
pub const RT_BUF_COMPARE: u16 = 44; // lexicographic unsigned bytes -> -1, 0, 1
pub const RT_BUF_LITERAL_EQ: u16 = 45;
pub const RT_LITERAL_EQ: u16 = 46;
pub const RT_ARRAY_FROM_LIST: u16 = 47;

// Darwin's stdlib binds these libc entry points as machine words. The
// native return convention is part of the ABI: int errors must widen
// from w0 with their sign, while ssize_t, off_t and pointers use x0.
pub(crate) struct SystemCall {
    pub name: &'static str,
    pub arity: usize,
    pub int_result: bool,
}

pub(crate) const SYSTEM_BASE: usize = 48;
pub(crate) const SYSTEM_CALLS: &[SystemCall] = &[
    SystemCall { name: "open", arity: 2, int_result: true },
    SystemCall { name: "creat", arity: 2, int_result: true },
    SystemCall { name: "close", arity: 1, int_result: true },
    SystemCall { name: "read", arity: 3, int_result: false },
    SystemCall { name: "write", arity: 3, int_result: false },
    SystemCall { name: "lseek", arity: 3, int_result: false },
    SystemCall { name: "rename", arity: 2, int_result: true },
    SystemCall { name: "mkdir", arity: 2, int_result: true },
    SystemCall { name: "unlink", arity: 1, int_result: true },
    SystemCall { name: "fsync", arity: 1, int_result: true },
    SystemCall { name: "fstat", arity: 2, int_result: true },
    SystemCall { name: "getpid", arity: 0, int_result: true },
    SystemCall { name: "__error", arity: 0, int_result: false },
];
pub const RT_IO_WRITE: u16 = (SYSTEM_BASE + SYSTEM_CALLS.len()) as u16;
pub const RT_MAP_PACKAGE: u16 = RT_IO_WRITE + 1;
pub const RT_IO_READ: u16 = RT_MAP_PACKAGE + 1;
pub const RT_ARENA_NEW: u16 = RT_IO_READ + 1;
pub const RT_ARENA_PHASE: u16 = RT_ARENA_NEW + 1;
pub const RT_ARENA_LEAVE: u16 = RT_ARENA_PHASE + 1;
pub const RT_RANDOM_BYTES: u16 = RT_ARENA_LEAVE + 1;
pub const RT_FS_MKDIR: u16 = RT_RANDOM_BYTES + 1;
pub const RT_FS_REMOVE: u16 = RT_FS_MKDIR + 1;
pub const RT_COUNT: usize = RT_FS_REMOVE as usize + 1;

pub(crate) fn system_call(id: usize) -> Option<&'static SystemCall> {
    SYSTEM_CALLS.get(id.checked_sub(SYSTEM_BASE)?)
}

pub(crate) fn system_import(name: &[u8], arity: usize) -> Option<RuntimeImport> {
    use crate::type_slab::CT_I64;
    let index = SYSTEM_CALLS.iter().position(|c| c.name.as_bytes() == name && c.arity == arity)?;
    const WORDS: &[u8] = &[CT_I64; 3];
    Some(RuntimeImport {
        body: ImportBody::Runtime((SYSTEM_BASE + index) as u16),
        params: &WORDS[..arity],
        result: CT_I64,
    })
}

/// The source ABI and the fast runtime ABI need not have identical
/// arguments. For instance processArgCount takes Unit, not an empty tuple
/// of machine arguments.
#[derive(Clone, Copy)]
pub(crate) enum ImportBody {
    Runtime(u16),
    SlotsNew,
    SlotsEnsureUnique,
    SlotsRead,
    SlotsTake,
    SlotsWrite,
    SlotsCopy,
    ArrayLen,
    ArrayGet { none: u32, some: u32 },
    MapPackage { ok: u32, err: u32 },
    PackageText { ok: u32, err: u32, string: u32, validate: u32 },
    IdentityWord,
    NonnegativeWord,
    Compare { signed: bool },
    WordCount { signed: bool },
    WordAt { signed: bool },
    IntArithmetic(u16),
    Division { signed: bool, remainder: bool },
    Sha256,
    CopyRange,
    Load { op: u16, width: u32 },
    Store { op: u16, width: u32 },
}

#[derive(Clone, Copy)]
pub(crate) struct RuntimeImport {
    pub body: ImportBody,
    pub params: &'static [u8],
    pub result: u8,
}

pub(crate) fn runtime_import(symbol: &[u8]) -> Option<RuntimeImport> {
    use crate::type_slab::{CT_BOOL, CT_I64, CT_PTR, CT_UNIT};
    use ImportBody::*;
    use crate::core_slab::{PRIM_ADD, PRIM_SUB, PRIM_MUL};
    let name = symbol.strip_prefix(b"cinch.runtime.")?;
    let (body, params, result): (_, &[_], _) = match name {
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        b"randomBytes" => (Runtime(RT_RANDOM_BYTES), &[CT_I64], CT_PTR),
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        b"fsMkdir" => (Runtime(RT_FS_MKDIR), &[CT_PTR, CT_BOOL], CT_I64),
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        b"fsRemove" => (Runtime(RT_FS_REMOVE), &[CT_PTR, CT_BOOL], CT_I64),
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        b"arenaNew" => (Runtime(RT_ARENA_NEW), &[CT_I64], CT_I64),
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        b"arenaEnterPhase" => (Runtime(RT_ARENA_PHASE), &[CT_I64], CT_I64),
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        b"arenaLeave" | b"arenaExitPhase" => (Runtime(RT_ARENA_LEAVE), &[CT_I64], CT_I64),
        b"processArgCount" => (Runtime(RT_CLI_ARGC), &[CT_UNIT], CT_I64),
        b"processArg" => (Runtime(RT_CLI_ARGV), &[CT_I64], CT_PTR),
        b"arrayFromList" => (Runtime(RT_ARRAY_FROM_LIST), &[CT_PTR], CT_PTR),
        b"slotsEnsureUnique" => (SlotsEnsureUnique, &[CT_PTR, CT_I64, CT_I64, CT_I64], CT_PTR),
        b"slotsNew" => (SlotsNew, &[CT_I64], CT_PTR),
        b"slotsTake" => (SlotsTake, &[CT_PTR, CT_I64], CT_I64),
        b"slotsRead" => (SlotsRead, &[CT_PTR, CT_I64], CT_I64),
        b"slotsCopy" => (SlotsCopy, &[CT_PTR, CT_I64, CT_PTR, CT_I64, CT_I64], CT_UNIT),
        b"slotsWrite" => (SlotsWrite, &[CT_PTR, CT_I64, CT_I64], CT_UNIT),
        b"arrayLen" | b"slotsLen" => (ArrayLen, &[CT_PTR], CT_I64),
        b"textSha256" => (Sha256, &[CT_PTR], CT_PTR),
        b"bytesCopy" => (CopyRange, &[CT_PTR, CT_PTR, CT_I64, CT_I64, CT_I64], CT_UNIT),
        b"bytesNew" => (Runtime(RT_BUF_NEW), &[CT_I64], CT_PTR),
        b"bytesLen" | b"bytesLenI64" => (Runtime(RT_BUF_LEN), &[CT_PTR], CT_I64),
        b"bytesData" => (Runtime(RT_BUF_DATA), &[CT_PTR], CT_I64),
        b"bytesCompare" => (Runtime(RT_BUF_COMPARE), &[CT_PTR, CT_PTR], CT_I64),
        b"bytesEq" => (Runtime(RT_BUF_EQ), &[CT_PTR, CT_PTR], CT_BOOL),
        // Mut actions execute eagerly in the native backend. Leaving the
        // region returns the already evaluated result in the same word.
        b"runMut" => (IdentityWord, &[CT_I64], CT_I64),
        b"intFromI64" | b"intToI64" => (IdentityWord, &[CT_I64], CT_I64),
        b"natWordCount" | b"intWordCount" =>
            (WordCount { signed: name == b"intWordCount" }, &[CT_I64], CT_I64),
        b"natWordAt" | b"intWordAt" =>
            (WordAt { signed: name == b"intWordAt" }, &[CT_I64, CT_I64], CT_I64),
        b"natCmp" | b"intCmp" =>
            (Compare { signed: name == b"intCmp" }, &[CT_I64, CT_I64], CT_I64),
        b"intNeg" => (IntArithmetic(PRIM_SUB), &[CT_I64], CT_I64),
        b"intAdd" => (IntArithmetic(PRIM_ADD), &[CT_I64, CT_I64], CT_I64),
        b"intSub" => (IntArithmetic(PRIM_SUB), &[CT_I64, CT_I64], CT_I64),
        b"intMul" => (IntArithmetic(PRIM_MUL), &[CT_I64, CT_I64], CT_I64),
        b"natDiv" | b"natRem" | b"intDiv" | b"intRem" =>
            (Division { signed: name.starts_with(b"int"), remainder: name.ends_with(b"Rem") },
             &[CT_I64, CT_I64], CT_I64),
        b"packageOffset" | b"natFromI64" | b"natToI64" | b"intFromNat" | b"intToNat" =>
            (NonnegativeWord, &[CT_I64], CT_I64),
        b"bytesGet" | b"bytesGetU8" | b"bytesGetU8At" =>
            (Load { op: RT_BUF_GET_U8, width: 1 }, &[CT_PTR, CT_I64], CT_I64),
        b"bytesLoadLe32" | b"bytesLoadLe32At" =>
            (Load { op: RT_BUF_GET_U32, width: 4 }, &[CT_PTR, CT_I64], CT_I64),
        b"bytesLoadU128" | b"bytesLoadU128At" =>
            (Load { op: RT_BUF_GET_U64, width: 16 }, &[CT_PTR, CT_I64], CT_PTR),
        b"bytesLoadLe64" | b"bytesLoadLe64At" =>
            (Load { op: RT_BUF_GET_U64, width: 8 }, &[CT_PTR, CT_I64], CT_I64),
        b"bytesSet" | b"bytesSetU8" | b"bytesSetU8At" =>
            (Store { op: RT_BUF_SET_U8, width: 1 }, &[CT_PTR, CT_I64, CT_I64], CT_UNIT),
        b"bytesStoreLe32" | b"bytesStoreLe32At" =>
            (Store { op: RT_BUF_SET_U32, width: 4 }, &[CT_PTR, CT_I64, CT_I64], CT_UNIT),
        b"bytesStoreLe64" | b"bytesStoreLe64At" =>
            (Store { op: RT_BUF_SET_U64, width: 8 }, &[CT_PTR, CT_I64, CT_I64], CT_UNIT),
        _ => return None,
    };
    Some(RuntimeImport { body, params, result })
}

/// Look up a built-in low-level Stage 4 runtime intrinsic by its FNV-1a name hash.
/// Returns `(rt_id, arity)`.
#[inline]
pub fn lookup_rt_intrinsic(h: u64) -> Option<(u16, u8)> {
    const H_BUF_NEW: u64 = fnv1a(b"buf-new");
    const H_BUF_LEN: u64 = fnv1a(b"buf-len");
    const H_BUF_DATA: u64 = fnv1a(b"buf-data");
    const H_BUF_PUSH_U8: u64 = fnv1a(b"buf-push-u8");
    const H_BUF_PUSH_U16: u64 = fnv1a(b"buf-push-u16");
    const H_BUF_PUSH_U32: u64 = fnv1a(b"buf-push-u32");
    const H_BUF_PUSH_U64: u64 = fnv1a(b"buf-push-u64");
    const H_BUF_PUSH_U32_BE: u64 = fnv1a(b"buf-push-u32-be");
    const H_BUF_PUSH_U64_BE: u64 = fnv1a(b"buf-push-u64-be");
    const H_BUF_PUSH_ZEROS: u64 = fnv1a(b"buf-push-zeros");
    const H_BUF_PUSH_BUF: u64 = fnv1a(b"buf-push-buf");
    const H_BUF_GET_U8: u64 = fnv1a(b"buf-get-u8");
    const H_BUF_GET_U32: u64 = fnv1a(b"buf-get-u32");
    const H_BUF_GET_U64: u64 = fnv1a(b"buf-get-u64");
    const H_BUF_SET_U8: u64 = fnv1a(b"buf-set-u8");
    const H_BUF_SET_U32: u64 = fnv1a(b"buf-set-u32");
    const H_BUF_SET_U64: u64 = fnv1a(b"buf-set-u64");
    const H_BUF_SET_U32_BE: u64 = fnv1a(b"buf-set-u32-be");
    const H_BUF_FREE: u64 = fnv1a(b"buf-free");
    const H_BUF_EQ: u64 = fnv1a(b"buf-eq");
    const H_BUF_SLICE_EQ: u64 = fnv1a(b"buf-slice-eq");
    const H_BUF_FNV1A: u64 = fnv1a(b"buf-fnv1a");
    const H_STR_TO_BUF: u64 = fnv1a(b"str-to-buf");
    const H_BUF_PUSH_STR: u64 = fnv1a(b"buf-push-str");
    const H_CLI_ARGC: u64 = fnv1a(b"cli-argc");
    const H_CLI_ARGV: u64 = fnv1a(b"cli-argv");
    const H_FS_READ_FILE: u64 = fnv1a(b"fs-read-file");
    const H_FS_WRITE_FILE: u64 = fnv1a(b"fs-write-file");
    const H_FS_WRITE_EXEC: u64 = fnv1a(b"fs-write-exec");
    const H_IO_WRITE: u64 = fnv1a(b"ioWrite");
    const H_IO_PRINT_BUF: u64 = fnv1a(b"io-print-buf");
    const H_IO_EPRINT_BUF: u64 = fnv1a(b"io-eprint-buf");
    const H_IO_PRINT_INT: u64 = fnv1a(b"io-print-int");
    const H_SHA256_PAGE: u64 = fnv1a(b"crypto-sha256-page");
    const H_TIME_NOW_NS: u64 = fnv1a(b"time-now-ns");
    const H_PAR_FOR: u64 = fnv1a(b"par-for");
    const H_SYS_EXIT: u64 = fnv1a(b"sys-exit");
    const H_BUF_SET_LEN: u64 = fnv1a(b"buf-set-len");
    const H_BUF_RESIZE_ZERO: u64 = fnv1a(b"buf-resize-zero");

    match h {
        H_BUF_NEW => Some((RT_BUF_NEW, 1)),
        H_BUF_LEN => Some((RT_BUF_LEN, 1)),
        H_BUF_DATA => Some((RT_BUF_DATA, 1)),
        H_BUF_PUSH_U8 => Some((RT_BUF_PUSH_U8, 2)),
        H_BUF_PUSH_U16 => Some((RT_BUF_PUSH_U16, 2)),
        H_BUF_PUSH_U32 => Some((RT_BUF_PUSH_U32, 2)),
        H_BUF_PUSH_U64 => Some((RT_BUF_PUSH_U64, 2)),
        H_BUF_PUSH_U32_BE => Some((RT_BUF_PUSH_U32_BE, 2)),
        H_BUF_PUSH_U64_BE => Some((RT_BUF_PUSH_U64_BE, 2)),
        H_BUF_PUSH_ZEROS => Some((RT_BUF_PUSH_ZEROS, 2)),
        H_BUF_PUSH_BUF => Some((RT_BUF_PUSH_BUF, 4)),
        H_BUF_GET_U8 => Some((RT_BUF_GET_U8, 2)),
        H_BUF_GET_U32 => Some((RT_BUF_GET_U32, 2)),
        H_BUF_GET_U64 => Some((RT_BUF_GET_U64, 2)),
        H_BUF_SET_U8 => Some((RT_BUF_SET_U8, 3)),
        H_BUF_SET_U32 => Some((RT_BUF_SET_U32, 3)),
        H_BUF_SET_U64 => Some((RT_BUF_SET_U64, 3)),
        H_BUF_SET_U32_BE => Some((RT_BUF_SET_U32_BE, 3)),
        H_BUF_FREE => Some((RT_BUF_FREE, 1)),
        H_BUF_EQ => Some((RT_BUF_EQ, 2)),
        H_BUF_SLICE_EQ => Some((RT_BUF_SLICE_EQ, 4)),
        H_BUF_FNV1A => Some((RT_BUF_FNV1A, 3)),
        H_STR_TO_BUF => Some((RT_STR_TO_BUF, 1)),
        H_BUF_PUSH_STR => Some((RT_BUF_PUSH_STR, 2)),
        H_CLI_ARGC => Some((RT_CLI_ARGC, 0)),
        H_CLI_ARGV => Some((RT_CLI_ARGV, 1)),
        H_FS_READ_FILE => Some((RT_FS_READ_FILE, 1)),
        H_FS_WRITE_FILE => Some((RT_FS_WRITE_FILE, 2)),
        H_FS_WRITE_EXEC => Some((RT_FS_WRITE_EXEC, 2)),
        H_IO_WRITE => Some((RT_IO_WRITE, 1)),
        H_IO_PRINT_BUF => Some((RT_IO_PRINT_BUF, 1)),
        H_IO_EPRINT_BUF => Some((RT_IO_EPRINT_BUF, 1)),
        H_IO_PRINT_INT => Some((RT_IO_PRINT_INT, 1)),
        H_SHA256_PAGE => Some((RT_SHA256_PAGE, 5)),
        H_TIME_NOW_NS => Some((RT_TIME_NOW_NS, 0)),
        H_PAR_FOR => Some((RT_PAR_FOR, 3)),
        H_SYS_EXIT => Some((RT_SYS_EXIT, 1)),
        H_BUF_SET_LEN => Some((RT_BUF_SET_LEN, 2)),
        H_BUF_RESIZE_ZERO => Some((RT_BUF_RESIZE_ZERO, 2)),
        _ => None,
    }
}

/// Look up a built-in scalar/bitwise primitive function by FNV-1a name hash.
/// Returns `(prim_opcode, arity)` (arity 1 = unary, 2 = binary).
#[inline]
pub fn lookup_prim_fn(h: u64) -> Option<(u16, u8)> {
    use crate::core_slab::*;
    const H_WADD: u64 = fnv1a(b"wrapping-add-u64");
    const H_WSUB: u64 = fnv1a(b"wrapping-sub-u64");
    const H_WMUL: u64 = fnv1a(b"wrapping-mul-u64");
    const H_WADD32: u64 = fnv1a(b"wrapping-add-u32");
    const H_WSUB32: u64 = fnv1a(b"wrapping-sub-u32");
    const H_BAND: u64 = fnv1a(b"band-u64");
    const H_BIT_AND: u64 = fnv1a(b"bit-and-u64");
    const H_BAND32: u64 = fnv1a(b"band-u32");
    const H_BOR: u64 = fnv1a(b"bor-u64");
    const H_BIT_OR: u64 = fnv1a(b"bit-or-u64");
    const H_BOR32: u64 = fnv1a(b"bor-u32");
    const H_BXOR: u64 = fnv1a(b"bxor-u64");
    const H_BIT_XOR: u64 = fnv1a(b"bit-xor-u64");
    const H_SHL: u64 = fnv1a(b"shl-u64");
    const H_SHL32: u64 = fnv1a(b"shl-u32");
    const H_SHR: u64 = fnv1a(b"shr-u64");
    const H_SHR32: u64 = fnv1a(b"shr-u32");
    const H_LT_U64: u64 = fnv1a(b"lt-u64");
    const H_LE_U64: u64 = fnv1a(b"le-u64");
    const H_GT_U64: u64 = fnv1a(b"gt-u64");
    const H_GE_U64: u64 = fnv1a(b"ge-u64");
    const H_EQ_U64: u64 = fnv1a(b"eq-u64");
    const H_NE_U64: u64 = fnv1a(b"ne-u64");
    const H_DIV_U64: u64 = fnv1a(b"div-u64");
    const H_MOD_U64: u64 = fnv1a(b"mod-u64");
    const H_NOT: u64 = fnv1a(b"not");
    const H_BNOT: u64 = fnv1a(b"bnot-u64");

    match h {
        H_WADD | H_WADD32 => Some((PRIM_ADD, 2)),
        H_WSUB | H_WSUB32 => Some((PRIM_SUB, 2)),
        H_WMUL => Some((PRIM_MUL, 2)),
        H_BAND | H_BIT_AND | H_BAND32 => Some((PRIM_BIT_AND, 2)),
        H_BOR | H_BIT_OR | H_BOR32 => Some((PRIM_BIT_OR, 2)),
        H_BXOR | H_BIT_XOR => Some((PRIM_BIT_XOR, 2)),
        H_SHL | H_SHL32 => Some((PRIM_SHL, 2)),
        H_SHR | H_SHR32 => Some((PRIM_SHR, 2)),
        H_LT_U64 => Some((PRIM_ULT, 2)),
        H_LE_U64 => Some((PRIM_ULE, 2)),
        H_GT_U64 => Some((PRIM_UGT, 2)),
        H_GE_U64 => Some((PRIM_UGE, 2)),
        H_EQ_U64 => Some((PRIM_EQ, 2)),
        H_NE_U64 => Some((PRIM_NEQ, 2)),
        H_DIV_U64 => Some((PRIM_UDIV, 2)),
        H_MOD_U64 => Some((PRIM_UMOD, 2)),
        H_NOT => Some((PRIM_NOT, 1)),
        H_BNOT => Some((PRIM_BNOT, 1)),
        _ => None,
    }
}

/// Identity/cast helper hashes that compile to a zero-cost value pass-through (`u8-to-u64`, etc.).
#[inline]
pub fn is_identity_cast_fn(h: u64) -> bool {
    const CASTS: &[u64] = &[
        // Refinement evidence is erased. The carrier already has the result ABI.
        fnv1a(b"unrefine"),
        fnv1a(b"u8-to-u64"),
        fnv1a(b"u16-to-u64"),
        fnv1a(b"u32-to-u64"),
        fnv1a(b"u64-to-u32"),
        fnv1a(b"u64-to-u16"),
        fnv1a(b"u64-to-u8"),
        fnv1a(b"i64-to-u64"),
        fnv1a(b"u64-to-i64"),
        fnv1a(b"nat-to-u64"),
        fnv1a(b"u64-to-nat"),
    ];
    CASTS.contains(&h)
}

// ── In-Process `ByteBuf` Host Runtime (for `MAP_JIT` parity with `rt_emit.rs`) ──

#[repr(C)]
pub struct Stage4ByteBuf {
    pub data: *mut u8,
    pub len: u64,
    pub cap: u64,
}

#[inline]
unsafe fn buf_ensure(b: *mut Stage4ByteBuf, extra: u64) {
    let need = (*b).len.saturating_add(extra);
    if need <= (*b).cap {
        return;
    }
    let mut new_cap = (*b).cap.max(64);
    while new_cap < need {
        new_cap = new_cap.saturating_mul(2);
    }
    let new_ptr = if (*b).cap == 0 || (*b).data.is_null() {
        let p = libc::malloc(new_cap as usize) as *mut u8;
        if (*b).len > 0 && !(*b).data.is_null() {
            libc::memcpy(p as *mut libc::c_void, (*b).data as *const libc::c_void, (*b).len as usize);
        }
        p
    } else {
        libc::realloc((*b).data as *mut libc::c_void, new_cap as usize) as *mut u8
    };
    (*b).data = new_ptr;
    (*b).cap = new_cap;
}

unsafe extern "C" fn jit_buf_eq(a: *const Stage4ByteBuf, b: *const Stage4ByteBuf) -> u64 {
    ((*a).len == (*b).len && jit_buf_compare(a, b) == 0) as u64
}

unsafe extern "C" fn jit_buf_compare(a: *const Stage4ByteBuf, b: *const Stage4ByteBuf) -> i64 {
    let len = (*a).len.min((*b).len);
    if len != 0 {
        let cmp = libc::memcmp((*a).data.cast(), (*b).data.cast(), len as usize);
        if cmp != 0 { return cmp.signum().into(); }
    }
    (*a).len.cmp(&(*b).len) as i64
}

unsafe fn literal_bytes<'a>(s: *const u8) -> &'a [u8] {
    std::slice::from_raw_parts(s.add(8), s.cast::<u64>().read_unaligned() as usize)
}

unsafe extern "C" fn jit_literal_eq(a: *const u8, b: *const u8) -> u64 {
    (literal_bytes(a) == literal_bytes(b)) as u64
}

unsafe extern "C" fn jit_buf_literal_eq(a: *const Stage4ByteBuf, b: *const u8) -> u64 {
    let literal = literal_bytes(b);
    ((*a).len == literal.len() as u64 && (literal.is_empty() ||
        libc::memcmp((*a).data.cast(), literal.as_ptr().cast(), literal.len()) == 0)) as u64
}

unsafe extern "C" fn jit_str_to_buf(s: *const u8) -> *mut Stage4ByteBuf {
    let b = libc::malloc(std::mem::size_of::<Stage4ByteBuf>()) as *mut Stage4ByteBuf;
    (*b).data = s.add(8).cast_mut();
    (*b).len = s.cast::<u64>().read_unaligned();
    (*b).cap = 0;
    b
}

unsafe extern "C" fn jit_array_from_list(mut list: *const u64) -> *mut Stage4ByteBuf {
    let buf = jit_buf_new(0);
    while !list.is_null() {
        jit_buf_push_u64(buf, *list);
        list = *list.add(1) as *const u64;
    }
    buf
}

pub unsafe extern "C" fn jit_buf_new(cap: u64) -> *mut Stage4ByteBuf {
    let c = cap.max(64);
    let b = libc::malloc(std::mem::size_of::<Stage4ByteBuf>()) as *mut Stage4ByteBuf;
    (*b).data = libc::malloc(c as usize) as *mut u8;
    (*b).len = 0;
    (*b).cap = c;
    b
}

pub unsafe extern "C" fn jit_buf_len(b: *const Stage4ByteBuf) -> u64 {
    if b.is_null() { 0 } else { (*b).len }
}

pub unsafe extern "C" fn jit_buf_data(b: *const Stage4ByteBuf) -> *mut u8 {
    if b.is_null() { std::ptr::null_mut() } else { (*b).data }
}

pub unsafe extern "C" fn jit_buf_push_u8(b: *mut Stage4ByteBuf, v: u64) -> *mut Stage4ByteBuf {
    buf_ensure(b, 1);
    *(*b).data.add((*b).len as usize) = v as u8;
    (*b).len += 1;
    b
}

pub unsafe extern "C" fn jit_buf_push_u32(b: *mut Stage4ByteBuf, v: u64) -> *mut Stage4ByteBuf {
    buf_ensure(b, 4);
    std::ptr::write_unaligned((*b).data.add((*b).len as usize) as *mut u32, (v as u32).to_le());
    (*b).len += 4;
    b
}

pub unsafe extern "C" fn jit_buf_push_u64(b: *mut Stage4ByteBuf, v: u64) -> *mut Stage4ByteBuf {
    buf_ensure(b, 8);
    std::ptr::write_unaligned((*b).data.add((*b).len as usize) as *mut u64, v.to_le());
    (*b).len += 8;
    b
}

pub unsafe extern "C" fn jit_buf_get_u8(b: *const Stage4ByteBuf, off: u64) -> u64 {
    if b.is_null() || off >= (*b).len { 0 } else { *(*b).data.add(off as usize) as u64 }
}

pub unsafe extern "C" fn jit_buf_get_u32(b: *const Stage4ByteBuf, off: u64) -> u64 {
    if b.is_null() || off + 4 > (*b).len { 0 } else {
        u32::from_le(std::ptr::read_unaligned((*b).data.add(off as usize) as *const u32)) as u64
    }
}

pub unsafe extern "C" fn jit_buf_get_u64(b: *const Stage4ByteBuf, off: u64) -> u64 {
    if b.is_null() || off + 8 > (*b).len { 0 } else {
        u64::from_le(std::ptr::read_unaligned((*b).data.add(off as usize) as *const u64))
    }
}

pub unsafe extern "C" fn jit_buf_set_u32(b: *mut Stage4ByteBuf, off: u64, v: u64) -> *mut Stage4ByteBuf {
    if !b.is_null() && off + 4 <= (*b).len {
        std::ptr::write_unaligned((*b).data.add(off as usize) as *mut u32, (v as u32).to_le());
    }
    b
}

pub unsafe extern "C" fn jit_buf_fnv1a(b: *const Stage4ByteBuf, off: u64, len: u64) -> u64 {
    if b.is_null() || off + len > (*b).len { return 0xcbf2_9ce4_8422_2325; }
    let s = std::slice::from_raw_parts((*b).data.add(off as usize), len as usize);
    fnv1a(s)
}

#[cfg(unix)]
unsafe extern "C" fn jit_map_package(fd: i64, len: u64) -> i64 {
    // The import checks the descriptor and size before entering the runtime.
    let data = libc::mmap(std::ptr::null_mut(), len as usize, libc::PROT_READ,
                           libc::MAP_PRIVATE, fd as i32, 0);
    if data == libc::MAP_FAILED {
        return -i64::from(std::io::Error::last_os_error().raw_os_error().unwrap_or(libc::EIO));
    }
    let buf = libc::malloc(std::mem::size_of::<Stage4ByteBuf>()).cast::<Stage4ByteBuf>();
    if buf.is_null() {
        libc::munmap(data, len as usize);
        return -i64::from(libc::ENOMEM);
    }
    buf.write(Stage4ByteBuf { data: data.cast(), len, cap: 0 });
    buf as i64
}

unsafe extern "C" fn jit_io_read(len: u64) -> *mut Stage4ByteBuf {
    let buf = jit_buf_new(len);
    while (*buf).len < len {
        let n = libc::read(0, (*buf).data.add((*buf).len as usize).cast(), (len - (*buf).len) as usize);
        if n <= 0 { break; }
        (*buf).len += n as u64;
    }
    buf
}

unsafe extern "C" fn jit_io_write(buf: *const Stage4ByteBuf) -> u64 {
    use std::io::Write;
    if (*buf).len > 0 {
        let bytes = std::slice::from_raw_parts((*buf).data, (*buf).len as usize);
        let mut out = std::io::stdout().lock();
        if out.write_all(bytes).and_then(|_| out.flush()).is_err() {
            std::process::abort();
        }
    }
    0
}

/// Resolve a built-in `RT_*` helper ID to an in-process function pointer (for `MAP_JIT` mode).
pub fn jit_rt_fn_addr(rt_id: u16) -> u64 {
    #[cfg(target_os = "macos")]
    if let Some(call) = system_call(rt_id as usize) {
        let name = std::ffi::CString::new(call.name).unwrap();
        return unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) as u64 };
    }
    match rt_id {
        RT_ALLOC_CTOR => stage4_alloc_ctor as *const () as u64,
        RT_ALLOC_CLOSURE => stage4_alloc_closure as *const () as u64,
        RT_RC_DUP => stage4_rc_dup as *const () as u64,
        RT_RC_DROP => stage4_rc_drop as *const () as u64,
        RT_BUF_LITERAL_EQ => jit_buf_literal_eq as *const () as u64,
        RT_LITERAL_EQ => jit_literal_eq as *const () as u64,
        RT_BUF_EQ => jit_buf_eq as *const () as u64,
        RT_BUF_COMPARE => jit_buf_compare as *const () as u64,
        RT_STR_TO_BUF => jit_str_to_buf as *const () as u64,
        #[cfg(unix)]
        RT_MAP_PACKAGE => jit_map_package as *const () as u64,
        RT_IO_READ => jit_io_read as *const () as u64,
        RT_IO_WRITE => jit_io_write as *const () as u64,
        RT_MEMMOVE => libc::memmove as *const () as u64,
        RT_ARRAY_FROM_LIST => jit_array_from_list as *const () as u64,
        RT_BUF_NEW => jit_buf_new as *const () as u64,
        RT_BUF_LEN => jit_buf_len as *const () as u64,
        RT_BUF_DATA => jit_buf_data as *const () as u64,
        RT_BUF_PUSH_U8 => jit_buf_push_u8 as *const () as u64,
        RT_BUF_PUSH_U32 => jit_buf_push_u32 as *const () as u64,
        RT_BUF_PUSH_U64 => jit_buf_push_u64 as *const () as u64,
        RT_BUF_GET_U8 => jit_buf_get_u8 as *const () as u64,
        RT_BUF_GET_U32 => jit_buf_get_u32 as *const () as u64,
        RT_BUF_GET_U64 => jit_buf_get_u64 as *const () as u64,
        RT_BUF_SET_U32 => jit_buf_set_u32 as *const () as u64,
        RT_BUF_FNV1A => jit_buf_fnv1a as *const () as u64,
        _ => 0,
    }
}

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
