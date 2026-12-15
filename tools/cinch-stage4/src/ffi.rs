//! C-ABI FFI surface for embedding the Stage 4 single-process 18-core + Metal GPU
//! compiler engine into both the self-hosted Cinch compiler and the Rust seed.

use crate::aarch64::compile_aarch64_parallel;
use crate::check::check_and_lower_all;
use crate::cpu_lex::lex_and_split_cpu;
use crate::ir_slab::lower_and_analyze_ir;
use crate::macho_link::{build_macho_arm64_image, write_macho_executable, JitSlab};
use crate::parser::{fnv1a, parse_all_decls_parallel};
use crate::slab::{
    discover_stdlib_modules, ingest_memory_modules, ingest_source_slab, init_stage4_threads,
};
use std::ffi::CStr;
use std::os::raw::c_char;
use std::path::Path;
use std::time::Instant;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Stage4BuildStats {
    pub modules: u32,
    pub tokens: u32,
    pub decls: u32,
    pub ast_nodes: u32,
    pub core_nodes: u32,
    pub ir_insts: u32,
    pub fns: u32,
    pub arm64_bytes: u32,
    pub macho_bytes: u32,
    pub parse_errors: u32,
    pub ownership_errors: u32,
    pub total_ms_x100: u32, // milliseconds * 100 (fixed-point 0.01 ms precision)
}

/// Compile an entire Cinch package/stdlib directory from disk through all 5 Stage 4 phases
/// into a signed Apple Silicon ARM64 Mach-O image (optionally writing to `out_macho_path`).
/// Returns `0` on success, non-zero on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cinch_stage4_compile_dir(
    dir_path: *const c_char,
    out_macho_path: *const c_char,
    out_stats: *mut Stage4BuildStats,
) -> i32 {
    if dir_path.is_null() {
        return -1;
    }
    init_stage4_threads();
    let t0 = Instant::now();
    let dir_str = match CStr::from_ptr(dir_path).to_str() {
        Ok(s) => s,
        Err(_) => return -2,
    };
    let modules = match discover_stdlib_modules(Path::new(dir_str)) {
        Ok(m) => m,
        Err(_) => return -3,
    };
    let slab = match ingest_source_slab(&modules) {
        Ok(s) => s,
        Err(_) => return -4,
    };
    let tok = lex_and_split_cpu(&slab);
    let ast = parse_all_decls_parallel(&tok);
    let (hdr, core) = check_and_lower_all(&slab, &tok, &ast);
    let ir = lower_and_analyze_ir(&core);
    let code = compile_aarch64_parallel(&ir, hdr.defs.len());

    let macho_bytes = if !out_macho_path.is_null() {
        if let Ok(out_s) = CStr::from_ptr(out_macho_path).to_str() {
            match write_macho_executable(&code, None, Path::new(out_s), "cinch.stage4") {
                Ok(st) => st.total_bytes,
                Err(_) => return -5,
            }
        } else {
            return -6;
        }
    } else {
        let (img, _) = build_macho_arm64_image(&code.words, None, "cinch.stage4");
        img.len()
    };

    if !out_stats.is_null() {
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        *out_stats = Stage4BuildStats {
            modules: slab.files.len() as u32,
            tokens: tok.kind.len() as u32,
            decls: tok.decls.len() as u32,
            ast_nodes: ast.tag.len() as u32,
            core_nodes: core.tag.len() as u32,
            ir_insts: ir.op.len() as u32,
            fns: code.fns.len() as u32,
            arm64_bytes: (code.words.len() * 4) as u32,
            macho_bytes: macho_bytes as u32,
            parse_errors: ast.error_count as u32,
            ownership_errors: core.ownership_violations as u32,
            total_ms_x100: (ms * 100.0) as u32,
        };
    }
    0
}

/// Compile a Cinch source buffer in memory through all 5 Stage 4 phases, load it into
/// `MAP_JIT`, call zero-arg `entry_name`, and write its `i64` result into `out_val`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cinch_stage4_jit_eval_i64(
    source_utf8: *const c_char,
    entry_name: *const c_char,
    out_val: *mut i64,
) -> i32 {
    if source_utf8.is_null() || entry_name.is_null() || out_val.is_null() {
        return -1;
    }
    let src = match CStr::from_ptr(source_utf8).to_str() {
        Ok(s) => s,
        Err(_) => return -2,
    };
    let entry = match CStr::from_ptr(entry_name).to_str() {
        Ok(s) => s,
        Err(_) => return -3,
    };
    let slab = match ingest_memory_modules(&[("main", src)]) {
        Ok(s) => s,
        Err(_) => return -4,
    };
    let tok = lex_and_split_cpu(&slab);
    let ast = parse_all_decls_parallel(&tok);
    let (hdr, core) = check_and_lower_all(&slab, &tok, &ast);
    let ir = lower_and_analyze_ir(&core);
    let code = compile_aarch64_parallel(&ir, hdr.defs.len());
    let jit = match JitSlab::from_words(&code.words) {
        Ok(j) => j,
        Err(_) => return -5,
    };
    let h = fnv1a(entry.as_bytes());
    let Some(f) = code.fns.iter().find(|f| f.name_hash == h) else {
        return -6;
    };
    *out_val = jit.fn0_i64(f.word_offset)();
    0
}
