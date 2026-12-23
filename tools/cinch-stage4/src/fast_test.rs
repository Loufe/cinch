//! In-Process `MAP_JIT` Fast Test Runner (`cinch test --fast`) and Native `meta` Evaluator.
//!
//! Compiles an entire Cinch module set ONCE into flat SoA `IrSlab` -> `RAGreedy` native
//! machine code -> a single `MAP_JIT` executable slab (macOS ARM64) or `mmap(RWX)` slab
//! (Linux x86-64), then runs every discovered `#[test]` function (and compile-time `meta`
//! functions) directly in-process in sub-millisecond total time with zero disk I/O,
//! zero `clang`/`ld64`, and zero codesign subprocesses!

use crate::ast_slab::{AST_DECL_ATTR, AST_DECL_VAL_DEF, AST_DECL_VAL_SIG};
use crate::classes::check_for_codegen;
use crate::cpu_lex::lex_and_split_cpu;
use crate::ir_slab::lower_and_analyze_ir_with_src;
use crate::parser::{fnv1a, parse_all_decls_parallel};
use crate::slab::{
    discover_stdlib_modules, ingest_memory_modules, ingest_source_slab_with_slice_size,
    CPU_SLICE_BYTES,
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Clone, Debug)]
pub struct TestCaseResult {
    pub name: String,
    pub passed: bool,
    pub raw_value: i64,
    pub elapsed_us: f64,
}

#[derive(Clone, Debug)]
pub struct FastTestReport {
    pub results: Vec<TestCaseResult>,
    pub passed: usize,
    pub failed: usize,
    pub compile_ms: f64,
    pub exec_ms: f64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ReturnExpectation {
    BoolTrue, // `Bool` -> nonzero passes
    ZeroOk,   // `Int` / `Unit` -> 0 passes
}

fn discover_tests(
    slab_bytes: &[u8],
    tok: &crate::cpu_lex::CpuTokenSlab,
    ast: &crate::ast_slab::AstSlab,
    filter: Option<&str>,
) -> Vec<(String, u64, ReturnExpectation)> {
    let mut ret_is_bool: HashMap<u64, bool> = HashMap::new();
    let mut tests: Vec<(String, u64, ReturnExpectation)> = Vec::new();
    let mut pending_test = false;

    for m in &ast.decl_metas {
        let Some(d) = tok.decls.get(m.decl_idx as usize) else {
            continue;
        };
        let s = d.tok_start as usize;
        let e = s + d.tok_len as usize;
        if m.decl_tag == AST_DECL_ATTR {
            let mut is_test = false;
            for t in s..e.min(tok.off.len()) {
                let off = tok.off[t] as usize;
                let len = tok.len[t] as usize;
                if off + len <= slab_bytes.len() && &slab_bytes[off..off + len] == b"test" {
                    is_test = true;
                    break;
                }
            }
            if is_test {
                pending_test = true;
            }
        } else if m.decl_tag == AST_DECL_VAL_SIG {
            if s < tok.hash.len() && e > s {
                let name_h = tok.hash[s];
                // Check last token of signature for `Bool`
                let last_t = (e - 1).min(tok.off.len().saturating_sub(1));
                let off = tok.off[last_t] as usize;
                let len = tok.len[last_t] as usize;
                let is_b = off + len <= slab_bytes.len() && &slab_bytes[off..off + len] == b"Bool";
                ret_is_bool.insert(name_h, is_b);
            }
        } else if m.decl_tag == AST_DECL_VAL_DEF {
            if pending_test && s < tok.off.len() {
                let off = tok.off[s] as usize;
                let len = tok.len[s] as usize;
                if off + len <= slab_bytes.len() {
                    let name = String::from_utf8_lossy(&slab_bytes[off..off + len]).into_owned();
                    let name_h = tok.hash[s];
                    if filter.map_or(true, |f| name.contains(f)) {
                        let exp = if ret_is_bool.get(&name_h).copied().unwrap_or(false) {
                            ReturnExpectation::BoolTrue
                        } else {
                            ReturnExpectation::ZeroOk
                        };
                        tests.push((name, name_h, exp));
                    }
                }
            }
            pending_test = false;
        } else {
            pending_test = false;
        }
    }
    tests
}

/// Compile and execute every `#[test]` function in `inputs` directly inside one
/// in-process `MAP_JIT` slab (zero disk I/O, zero codesign, sub-ms!).
pub fn run_fast_tests_jit(
    inputs: &[PathBuf],
    filter: Option<&str>,
) -> Result<FastTestReport, String> {
    let t0 = Instant::now();
    let mut mod_paths: Vec<(String, PathBuf)> = Vec::new();
    for inp in inputs {
        if inp.is_dir() {
            mod_paths.extend(discover_stdlib_modules(inp)?);
        } else {
            let name = inp
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("main")
                .to_owned();
            mod_paths.push((name, inp.clone()));
        }
    }
    let slab = ingest_source_slab_with_slice_size(&mod_paths, CPU_SLICE_BYTES)?;
    run_fast_tests_on_slab(&slab, filter, t0)
}

/// Run `#[test]` functions from an in-memory Cinch source string in `MAP_JIT`.
pub fn run_fast_tests_memory(src: &str, filter: Option<&str>) -> Result<FastTestReport, String> {
    let t0 = Instant::now();
    let slab = ingest_memory_modules(&[("test_mod", src)])?;
    run_fast_tests_on_slab(&slab, filter, t0)
}

fn run_fast_tests_on_slab(
    slab: &crate::slab::SourceSlab,
    filter: Option<&str>,
    t0: Instant,
) -> Result<FastTestReport, String> {
    let tok = lex_and_split_cpu(slab);
    let ast = parse_all_decls_parallel(&tok);
    if ast.error_count > 0 {
        return Err(format!("parse failed with {} error(s)", ast.error_count));
    }
    let tests = discover_tests(slab.bytes.as_slice(), &tok, &ast, filter);
    let (hdr, core) = check_for_codegen(slab, &tok, &ast);
    core.validate_byte_literals(slab, &tok)?;
    let ir = lower_and_analyze_ir_with_src(&core, slab.bytes.as_slice());

    let mut results = Vec::with_capacity(tests.len());
    let mut passed = 0usize;
    let mut failed = 0usize;

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        let code = crate::aarch64::compile_aarch64_parallel(&ir, hdr.defs.len());
        let jit = crate::macho_link::JitSlab::from_code_slab(&code, &ir.rodata)?;
        let compile_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let t_exec = Instant::now();
        for (name, nh, exp) in tests {
            let Some(fn_meta) = code.fns.iter().rev().find(|f| f.name_hash == nh) else {
                results.push(TestCaseResult {
                    name,
                    passed: false,
                    raw_value: -1,
                    elapsed_us: 0.0,
                });
                failed += 1;
                continue;
            };
            let tc0 = Instant::now();
            let raw = unsafe { jit.fn0_i64(fn_meta.word_offset)() };
            let elapsed_us = tc0.elapsed().as_secs_f64() * 1_000_000.0;
            let ok = match exp {
                ReturnExpectation::BoolTrue => raw != 0,
                ReturnExpectation::ZeroOk => raw == 0,
            };
            if ok {
                passed += 1;
            } else {
                failed += 1;
            }
            results.push(TestCaseResult {
                name,
                passed: ok,
                raw_value: raw,
                elapsed_us,
            });
        }
        let exec_ms = t_exec.elapsed().as_secs_f64() * 1000.0;
        return Ok(FastTestReport {
            results,
            passed,
            failed,
            compile_ms,
            exec_ms,
        });
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        let code = crate::x86_64::compile_x86_64_parallel(&ir, hdr.defs.len());
        let jit = crate::elf_link::LinuxJitSlab::from_bytes(&code.bytes)?;
        let compile_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let t_exec = Instant::now();
        for (name, nh, exp) in tests {
            let Some(fn_meta) = code.fns.iter().rev().find(|f| f.name_hash == nh) else {
                results.push(TestCaseResult {
                    name,
                    passed: false,
                    raw_value: -1,
                    elapsed_us: 0.0,
                });
                failed += 1;
                continue;
            };
            let tc0 = Instant::now();
            let raw = unsafe { jit.fn0_i64(fn_meta.byte_offset)() };
            let elapsed_us = tc0.elapsed().as_secs_f64() * 1_000_000.0;
            let ok = match exp {
                ReturnExpectation::BoolTrue => raw != 0,
                ReturnExpectation::ZeroOk => raw == 0,
            };
            if ok {
                passed += 1;
            } else {
                failed += 1;
            }
            results.push(TestCaseResult {
                name,
                passed: ok,
                raw_value: raw,
                elapsed_us,
            });
        }
        let exec_ms = t_exec.elapsed().as_secs_f64() * 1000.0;
        return Ok(FastTestReport {
            results,
            passed,
            failed,
            compile_ms,
            exec_ms,
        });
    }

    #[cfg(not(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "linux", target_arch = "x86_64")
    )))]
    {
        let _ = (hdr, ir, tests, results, passed, failed, t0);
        Err("MAP_JIT fast test runner requires macOS arm64 or Linux x86_64".into())
    }
}

/// Evaluate a compile-time `meta` / pure Cinch function (`0..=2` i64 args) directly inside
/// `MAP_JIT` native memory (zero subprocesses, sub-millisecond compile + native execution!).
pub fn eval_meta_fn_jit(src: &str, fn_name: &str, args: &[i64]) -> Result<i64, String> {
    let slab = ingest_memory_modules(&[("meta", src)])?;
    let tok = lex_and_split_cpu(&slab);
    let ast = parse_all_decls_parallel(&tok);
    if ast.error_count > 0 {
        return Err(format!("meta parse failed with {} error(s)", ast.error_count));
    }
    let (hdr, core) = check_for_codegen(&slab, &tok, &ast);
    let ir = lower_and_analyze_ir_with_src(&core, slab.bytes.as_slice());
    let target_h = fnv1a(fn_name.as_bytes());

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        let code = crate::aarch64::compile_aarch64_parallel(&ir, hdr.defs.len());
        let fn_meta = code
            .fns
            .iter()
            .rev()
            .find(|f| f.name_hash == target_h)
            .ok_or_else(|| format!("meta function `{fn_name}` not found"))?;
        let jit = crate::macho_link::JitSlab::from_code_slab(&code, &ir.rodata)?;
        let res = unsafe {
            match args.len() {
                0 => jit.fn0_i64(fn_meta.word_offset)(),
                1 => jit.fn1_i64(fn_meta.word_offset)(args[0]),
                _ => jit.fn2_i64(fn_meta.word_offset)(args[0], args[1]),
            }
        };
        return Ok(res);
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        let code = crate::x86_64::compile_x86_64_parallel(&ir, hdr.defs.len());
        let fn_meta = code
            .fns
            .iter()
            .rev()
            .find(|f| f.name_hash == target_h)
            .ok_or_else(|| format!("meta function `{fn_name}` not found"))?;
        let jit = crate::elf_link::LinuxJitSlab::from_bytes(&code.bytes)?;
        let res = unsafe {
            match args.len() {
                0 => jit.fn0_i64(fn_meta.byte_offset)(),
                1 => jit.fn1_i64(fn_meta.byte_offset)(args[0]),
                _ => jit.fn2_i64(fn_meta.byte_offset)(args[0], args[1]),
            }
        };
        return Ok(res);
    }

    #[cfg(not(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "linux", target_arch = "x86_64")
    )))]
    {
        let _ = (hdr, ir, target_h, args);
        Err("MAP_JIT meta evaluator requires macOS arm64 or Linux x86_64".into())
    }
}
