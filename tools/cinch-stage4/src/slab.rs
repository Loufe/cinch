//! Zero-copy flat SoA slab definitions shared identically between 18-core CPU threads,
//! Apple Silicon Metal GPU (`MTLStorageModeShared`), and Stage 4 Cinch FFI.

pub mod imports;

use rayon::prelude::*;
use std::ffi::CString;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

// Token tags and boundary flags come from the Cinch parser.
include!(concat!(env!("OUT_DIR"), "/token_tags.rs"));

/// `SliceDesc.flags`: bit 31 = slice starts mid-line, bit 30 = CPU-outlier pre-lexed slice, bits 0..29 = initial column / outlier index.
pub const SLICE_FLAG_MIDLINE: u32 = 1u32 << 31;
pub const SLICE_FLAG_CPU_OUTLIER: u32 = 1u32 << 30;
pub const CPU_OUTLIER_THRESHOLD: usize = 8192;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SliceDesc {
    pub start_off: u32,
    pub end_off: u32,
    pub mod_id: u32,
    pub flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModuleSpan {
    pub slice_start: u32,
    pub slice_count: u32,
    pub mod_id: u32,
    pub pad: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeclEntry {
    pub mod_id: u32,
    pub tok_start: u32,
    pub tok_len: u32,
    pub decl_kind: u32,
    pub content_hash: u64,
}

#[derive(Clone, Debug)]
pub struct FileEntry {
    pub mod_id: u32,
    pub mod_name: String,
    pub path: PathBuf,
    pub start_off: u32,
    pub len: u32,
}

/// Page-aligned anonymous mmap buffer (16 KiB Apple Silicon page-aligned,
/// zero single-threaded memset, directly wrappable via Metal `newBufferWithBytesNoCopy`).
pub struct MmapSlab {
    ptr: *mut u8,
    len: usize,
}

unsafe impl Send for MmapSlab {}
unsafe impl Sync for MmapSlab {}

impl MmapSlab {
    pub fn alloc_zeroed_pages(min_bytes: usize) -> Result<Self, String> {
        let page = 16384usize;
        let len = ((min_bytes.max(1) + page - 1) / page) * page;
        let ptr = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                len,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_PRIVATE | libc::MAP_ANON,
                -1,
                0,
            )
        };
        if ptr == libc::MAP_FAILED {
            return Err(format!("mmap({len}) failed"));
        }
        Ok(Self {
            ptr: ptr as *mut u8,
            len,
        })
    }

    #[inline]
    pub fn as_ptr(&self) -> *const u8 {
        self.ptr
    }

    #[inline]
    pub fn as_mut_ptr(&mut self) -> *mut u8 {
        self.ptr
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    #[inline]
    pub fn as_slice(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.ptr, self.len) }
    }
}

impl Drop for MmapSlab {
    fn drop(&mut self) {
        if !self.ptr.is_null() && self.len > 0 {
            unsafe {
                libc::munmap(self.ptr as *mut libc::c_void, self.len);
            }
        }
    }
}

pub struct SourceSlab {
    /// Page-aligned contiguous source bytes of all modules (16-byte aligned per file).
    pub bytes: MmapSlab,
    pub used_bytes: usize,
    pub files: Vec<FileEntry>,
    pub slices: Vec<SliceDesc>,
    pub modules: Vec<ModuleSpan>,
}

impl SourceSlab {
    /// Append a disjoint module batch, preserving byte offsets within each file.
    pub(crate) fn append(&mut self, other: Self) -> Result<(), String> {
        let end = self.used_bytes + other.used_bytes;
        if end > self.bytes.len() || end > u32::MAX as usize {
            return Err("SourceSlab virtual reservation exceeded".into());
        }
        let bytes = self.used_bytes as u32;
        let modules = self.files.len() as u32;
        let slices = self.slices.len() as u32;
        // Exclusive access to the destination mapping, checked capacity above.
        unsafe {
            std::ptr::copy_nonoverlapping(
                other.bytes.as_ptr(),
                self.bytes.as_mut_ptr().add(self.used_bytes),
                other.used_bytes,
            );
        }
        self.used_bytes = end;
        self.files.extend(other.files.into_iter().map(|mut f| {
            f.mod_id += modules;
            f.start_off += bytes;
            f
        }));
        self.slices.extend(other.slices.into_iter().map(|mut s| {
            s.mod_id += modules;
            s.start_off += bytes;
            s.end_off += bytes;
            s
        }));
        self.modules.extend(other.modules.into_iter().map(|mut m| {
            m.mod_id += modules;
            m.slice_start += slices;
            m
        }));
        Ok(())
    }
}

/// Pin the current thread to macOS `QOS_CLASS_USER_INTERACTIVE` so Apple Silicon XNU
/// keeps P-cores and E-cores at peak frequency with zero background throttling.
#[cfg(target_os = "macos")]
pub fn set_user_interactive_qos() {
    unsafe extern "C" {
        fn pthread_set_qos_class_self_np(qos_class: u32, relative_priority: i32) -> i32;
    }
    const QOS_CLASS_USER_INTERACTIVE: u32 = 0x21;
    unsafe {
        let _ = pthread_set_qos_class_self_np(QOS_CLASS_USER_INTERACTIVE, 0);
    }
}

#[cfg(not(target_os = "macos"))]
pub fn set_user_interactive_qos() {}

/// Initialize the global Rayon pool with `QOS_CLASS_USER_INTERACTIVE` on every core.
pub fn init_stage4_threads() {
    set_user_interactive_qos();
    let _ = rayon::ThreadPoolBuilder::new()
        .start_handler(|_| set_user_interactive_qos())
        .build_global();
}

/// Target slice size (~2 KiB) for line-aligned Metal GPU work distribution.
pub const TARGET_SLICE_BYTES: usize = 2048;
/// Coarse slice size (~32 KiB) for CPU ingest (skips scanning 95% of files completely!).
pub const CPU_SLICE_BYTES: usize = 32768;

/// Parse `packages/stdlib/package.toml` module list in exact manifest order (zero serial `stat` syscalls!).
pub fn discover_stdlib_modules(prelude_dir: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let manifest_path = prelude_dir.join("package.toml");
    let text = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("read {}: {e}", manifest_path.display()))?;
    let mut out = Vec::with_capacity(550);
    for line in text.lines() {
        let trimmed = line.trim_start();
        if !trimmed.starts_with("path") && !trimmed.contains("path =") && !trimmed.contains("path=") {
            continue;
        }
        if let Some(idx) = line.find("path") {
            let rest = &line[idx + 4..];
            if let Some(q1) = rest.find('"') {
                let rest2 = &rest[q1 + 1..];
                if let Some(q2) = rest2.find('"') {
                    let rel = &rest2[..q2];
                    if rel.ends_with(".cinch") {
                        let name = if rel == "prelude.cinch" {
                            "prelude".to_owned()
                        } else {
                            rel.trim_end_matches(".cinch").to_owned()
                        };
                        out.push((name, prelude_dir.join(rel)));
                    }
                }
            }
        }
    }
    Ok(out)
}

/// Split an oversized single line (> 4 KiB, e.g. generated Huffman tables) into ~2 KiB
/// mid-line slices at whitespace boundaries outside string/char literals and `--` comments.
fn push_line_or_split_long(
    bytes: &[u8],
    mod_id: u32,
    cur: usize,
    next: usize,
    out: &mut Vec<SliceDesc>,
) {
    if next - cur <= TARGET_SLICE_BYTES * 2 {
        out.push(SliceDesc {
            start_off: cur as u32,
            end_off: next as u32,
            mod_id,
            flags: 0,
        });
        return;
    }
    // Walk `[cur, next)` tracking quotes and `--` comments; split at spaces every ~2 KiB.
    let mut seg_start = cur;
    let mut line_origin = cur;
    let mut p = cur;
    let mut in_str = false;
    let mut in_char = false;
    let mut in_line_comment = false;
    while p < next {
        let b = bytes[p];
        if b == b'\n' {
            let prev_line_origin = line_origin;
            line_origin = p + 1;
            in_str = false;
            in_char = false;
            in_line_comment = false;
            p += 1;
            if p - seg_start >= TARGET_SLICE_BYTES {
                let flags = if seg_start == prev_line_origin || (seg_start > 0 && bytes[seg_start - 1] == b'\n') {
                    0
                } else {
                    SLICE_FLAG_MIDLINE | (seg_start.saturating_sub(prev_line_origin).min(0x3fff_ffff) as u32)
                };
                out.push(SliceDesc {
                    start_off: seg_start as u32,
                    end_off: p as u32,
                    mod_id,
                    flags,
                });
                seg_start = p;
            }
            continue;
        }
        if in_line_comment {
            p += 1;
            continue;
        }
        if in_str {
            if b == b'\\' && p + 1 < next {
                p += 2;
                continue;
            }
            if b == b'"' {
                in_str = false;
            }
            p += 1;
            continue;
        }
        if in_char {
            if b == b'\\' && p + 1 < next {
                p += 2;
                continue;
            }
            if b == b'\'' {
                in_char = false;
            }
            p += 1;
            continue;
        }
        if b == b'"' {
            in_str = true;
            p += 1;
        } else if b == b'\'' && p + 2 < next && (bytes[p + 1] == b'\\' || bytes[p + 2] == b'\'') {
            in_char = true;
            p += 1;
        } else if b == b'-' && p + 1 < next && bytes[p + 1] == b'-' {
            in_line_comment = true;
            p += 2;
        } else if (b == b' ' || b == b'\t') && p - seg_start >= TARGET_SLICE_BYTES {
            let split_at = p + 1;
            let flags = if seg_start == cur || bytes[seg_start - 1] == b'\n' {
                0
            } else {
                SLICE_FLAG_MIDLINE | (seg_start.saturating_sub(line_origin).min(0x3fff_ffff) as u32)
            };
            out.push(SliceDesc {
                start_off: seg_start as u32,
                end_off: split_at as u32,
                mod_id,
                flags,
            });
            seg_start = split_at;
            p = split_at;
        } else {
            p += 1;
        }
    }
    if seg_start < next {
        let flags = if seg_start == cur || seg_start == line_origin || bytes[seg_start - 1] == b'\n' {
            0
        } else {
            SLICE_FLAG_MIDLINE | (seg_start.saturating_sub(line_origin).min(0x3fff_ffff) as u32)
        };
        out.push(SliceDesc {
            start_off: seg_start as u32,
            end_off: next as u32,
            mod_id,
            flags,
        });
    }
}

/// Fast scan for `{-` block comments; splits files (and giant single-line tables!) into ~2 KiB slices!
fn slice_file_bytes(
    bytes: &[u8],
    mod_id: u32,
    start: usize,
    len: usize,
    target_slice_bytes: usize,
) -> Vec<SliceDesc> {
    if len == 0 {
        return Vec::new();
    }
    let end = start + len;
    if len <= target_slice_bytes {
        return vec![SliceDesc {
            start_off: start as u32,
            end_off: end as u32,
            mod_id,
            flags: 0,
        }];
    }

    // Quick scan for `{-` (99.4% of stdlib files have none!).
    let slice = &bytes[start..end];
    let has_bc = slice.windows(2).any(|w| w[0] == b'{' && w[1] == b'-');

    let mut out = Vec::with_capacity(len / target_slice_bytes + 2);
    if !has_bc {
        let mut cur = start;
        while cur < end {
            let target = (cur + target_slice_bytes).min(end);
            let next = if target >= end {
                end
            } else {
                let mut p = target;
                while p < end && bytes[p] != b'\n' {
                    p += 1;
                }
                if p < end { p + 1 } else { end }
            };
            if target_slice_bytes <= TARGET_SLICE_BYTES {
                push_line_or_split_long(bytes, mod_id, cur, next, &mut out);
            } else {
                out.push(SliceDesc {
                    start_off: cur as u32,
                    end_off: next as u32,
                    mod_id,
                    flags: 0,
                });
            }
            cur = next;
        }
        return out;
    }

    // Block-comment-aware slicing: track nesting depth and split at depth == 0 newlines!
    let mut cur = start;
    let mut depth: i32 = 0;
    let mut p = start;
    let mut in_str = false;
    while p < end {
        let b = bytes[p];
        if depth > 0 {
            if b == b'{' && p + 1 < end && bytes[p + 1] == b'-' {
                depth += 1;
                p += 2;
                continue;
            } else if b == b'-' && p + 1 < end && bytes[p + 1] == b'}' {
                depth -= 1;
                p += 2;
                continue;
            }
            p += 1;
            continue;
        }
        if in_str {
            if b == b'\\' && p + 1 < end {
                p += 2;
                continue;
            }
            if b == b'"' || b == b'\n' {
                in_str = false;
            }
            p += 1;
            continue;
        }
        if b == b'"' {
            in_str = true;
            p += 1;
        } else if b == b'-' && p + 1 < end && bytes[p + 1] == b'-' {
            p += 2;
            while p < end && bytes[p] != b'\n' {
                p += 1;
            }
        } else if b == b'{' && p + 1 < end && bytes[p + 1] == b'-' {
            depth += 1;
            p += 2;
        } else if b == b'\n' {
            p += 1;
            if p - cur >= target_slice_bytes {
                push_line_or_split_long(bytes, mod_id, cur, p, &mut out);
                cur = p;
            }
        } else {
            p += 1;
        }
    }
    if cur < end {
        push_line_or_split_long(bytes, mod_id, cur, end, &mut out);
    }
    out
}

/// Build an in-memory `SourceSlab` from `(mod_name, source_text)` pairs (used for JIT/test compilation).
pub fn ingest_memory_modules(sources: &[(&str, &str)]) -> Result<SourceSlab, String> {
    let mut total_bytes = 0usize;
    for &(_, s) in sources {
        total_bytes = (total_bytes + s.len() + 1 + 15) & !15;
    }
    let mut bytes = MmapSlab::alloc_zeroed_pages(total_bytes.max(4096))?;
    let mut files = Vec::with_capacity(sources.len());
    let mut slices = Vec::with_capacity(sources.len());
    let mut modules = Vec::with_capacity(sources.len());
    let mut off = 0usize;
    let dst_base = bytes.as_mut_ptr();
    for (idx, &(name, text)) in sources.iter().enumerate() {
        let len = text.len();
        unsafe {
            std::ptr::copy_nonoverlapping(text.as_ptr(), dst_base.add(off), len);
            *dst_base.add(off + len) = b'\n';
        }
        files.push(FileEntry {
            mod_id: idx as u32,
            mod_name: name.to_owned(),
            path: PathBuf::from(format!("{name}.cinch")),
            start_off: off as u32,
            len: len as u32,
        });
        slices.push(SliceDesc {
            start_off: off as u32,
            end_off: (off + len) as u32,
            mod_id: idx as u32,
            flags: 0,
        });
        modules.push(ModuleSpan {
            slice_start: idx as u32,
            slice_count: 1,
            mod_id: idx as u32,
            pad: 0,
        });
        off = (off + len + 1 + 15) & !15;
    }
    Ok(SourceSlab {
        bytes,
        used_bytes: total_bytes,
        files,
        slices,
        modules,
    })
}

/// Ultra-fast 18-core SINGLE-PASS parallel ingest directly into ONE page-aligned virtual `MmapSlab`.
pub fn ingest_source_slab(module_paths: &[(String, PathBuf)]) -> Result<SourceSlab, String> {
    ingest_source_slab_with_slice_size(module_paths, CPU_SLICE_BYTES)
}

pub fn ingest_source_slab_with_slice_size(
    module_paths: &[(String, PathBuf)],
    target_slice_bytes: usize,
) -> Result<SourceSlab, String> {
    use std::sync::atomic::{AtomicUsize, Ordering};

    // Reserve generous virtual address space (64 MiB min, or 256 KiB/file); macOS faults ONLY written pages!
    let reserve_bytes = (module_paths.len() * 131_072).max(64 * 1024 * 1024);
    let bytes = MmapSlab::alloc_zeroed_pages(reserve_bytes)?;
    let base_addr = bytes.as_ptr() as usize;
    let bump = AtomicUsize::new(0);

    // Single parallel pass: open + fstat + bump-alloc + pread + close!
    let per_file: Result<Vec<Option<(String, PathBuf, u32, u32)>>, String> = module_paths
        .par_iter()
        .map(|(name, path)| {
            let cpath = CString::new(path.as_os_str().as_bytes())
                .map_err(|e| format!("invalid path {}: {e}", path.display()))?;
            let fd = unsafe { libc::open(cpath.as_ptr(), libc::O_RDONLY) };
            if fd < 0 {
                let err = std::io::Error::last_os_error();
                if err.kind() == std::io::ErrorKind::NotFound {
                    return Ok(None);
                }
                return Err(format!("open {}: {err}", path.display()));
            }
            let mut st: libc::stat = unsafe { std::mem::zeroed() };
            if unsafe { libc::fstat(fd, &mut st) } != 0 {
                let err = std::io::Error::last_os_error();
                unsafe { libc::close(fd) };
                return Err(format!("fstat {}: {err}", path.display()));
            }
            let len = st.st_size as usize;
            let slot_bytes = (len + 1 + 15) & !15;
            let start = bump.fetch_add(slot_bytes, Ordering::Relaxed);
            if start + slot_bytes > reserve_bytes {
                unsafe { libc::close(fd) };
                return Err("SourceSlab virtual reservation exceeded".into());
            }
            let mut done = 0usize;
            while done < len {
                let n = unsafe {
                    libc::pread(
                        fd,
                        (base_addr + start + done) as *mut libc::c_void,
                        len - done,
                        done as libc::off_t,
                    )
                };
                if n < 0 {
                    let err = std::io::Error::last_os_error();
                    unsafe { libc::close(fd) };
                    return Err(format!("pread {}: {err}", path.display()));
                }
                if n == 0 {
                    break;
                }
                done += n as usize;
            }
            unsafe {
                *((base_addr + start + len) as *mut u8) = b'\n';
                libc::close(fd);
            }
            Ok(Some((name.clone(), path.clone(), start as u32, len as u32)))
        })
        .collect();

    let total_bytes = bump.load(Ordering::Relaxed);
    let files: Vec<FileEntry> = per_file?
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(idx, (name, path, start_off, len))| FileEntry {
            mod_id: idx as u32,
            mod_name: name,
            path,
            start_off,
            len,
        })
        .collect();

    // Parallel block-comment-safe slicing (in deterministic mod_id order)
    let slice_ref = bytes.as_slice();
    let per_mod_slices: Vec<Vec<SliceDesc>> = files
        .par_iter()
        .map(|f| slice_file_bytes(slice_ref, f.mod_id, f.start_off as usize, f.len as usize, target_slice_bytes))
        .collect();

    let total_slices: usize = per_mod_slices.iter().map(|v| v.len()).sum();
    let mut slices = Vec::with_capacity(total_slices);
    let mut modules = Vec::with_capacity(files.len());
    for (idx, ms) in per_mod_slices.into_iter().enumerate() {
        let s_start = slices.len() as u32;
        let s_count = ms.len() as u32;
        slices.extend(ms);
        modules.push(ModuleSpan {
            slice_start: s_start,
            slice_count: s_count,
            mod_id: idx as u32,
            pad: 0,
        });
    }

    Ok(SourceSlab {
        bytes,
        used_bytes: total_bytes,
        files,
        slices,
        modules,
    })
}
