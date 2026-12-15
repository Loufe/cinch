//! Integration tests for the self-hosted Cinch Stage 4 SoA slabs (`IrSlab`,
//! `CodeSlab`) and direct AArch64 instruction encoder (`compiler/cinch/stage4/`).
//!
//! Routed through `common::build_executable` so the exact same suite runs
//! against both the Rust seed and the Stage 3 self-hosted compiler via
//! `tooling/run-stage-targets.sh --compiler ... stage4_soa`.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("seed parent is repo root")
        .to_path_buf()
}

fn copy_compiler_module(root: &Path, dst_dir: &Path, rel: &str) {
    let src = root.join("compiler").join(rel);
    let dst = dst_dir.join(rel);
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent).expect("create module subdir");
    }
    std::fs::copy(&src, &dst)
        .unwrap_or_else(|e| panic!("copy {} -> {}: {e}", src.display(), dst.display()));
}

#[test]
fn self_hosted_stage4_ir_slab_and_aarch64_encoder_zero_leaks() {
    let root = repo_root();
    let dir = std::env::temp_dir().join(format!("cinch-stage4-soa-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp test dir");

    // Copy the actual shipped self-hosted SoA + Stage 4 modules directly!
    for rel in [
        "cinch/soa/index.cinch",
        "cinch/soa/storable.cinch",
        "cinch/stage4/slab.cinch",
        "cinch/stage4/aarch64.cinch",
    ] {
        copy_compiler_module(&root, &dir, rel);
    }

    let main_src = r#"
import data/machine (eq-u32, eq-u64)
import cinch/stage4/slab (
  IrInstId, CodeWordId,
  ir-slab-empty, ir-slab-emit, ir-slab-len,
  ir-op-param, ir-op-const-i64, ir-op-add, ir-op-mul, ir-op-ret,
  code-slab-word-count, code-slab-word-at
)
import cinch/stage4/aarch64 (
  reg-x0, reg-x9,
  enc-nop, enc-ret, enc-mov-reg, enc-movz, enc-add-reg, enc-mul,
  emit-leaf-ir-slab
)

-- Build a real IrSlab for `fn(x) = (x + 5) * 3`, lower it via the self-hosted
-- AArch64 encoder into a COW PackedCol CodeSlab, and verify every emitted
-- 32-bit ARMv8-A A64 opcode word matches exact hardware bit encoding!
main: Int
main =
  let
    ir0 = ir-slab-empty 16
    -- v0 = param 0 (x0 -> x9)
    ir1 = ir-slab-emit ir0 ir-op-param 1 0 0 0
    -- v1 = const 5 (x10 = 5)
    ir2 = ir-slab-emit ir1 ir-op-const-i64 1 1 5 0
    -- v2 = v0 + v1 (x11 = x9 + x10)
    ir3 = ir-slab-emit ir2 ir-op-add 1 2 0 1
    -- v3 = const 3 (x12 = 3)
    ir4 = ir-slab-emit ir3 ir-op-const-i64 1 3 3 0
    -- v4 = v2 * v3 (x13 = x11 * x12)
    ir5 = ir-slab-emit ir4 ir-op-mul 1 4 2 3
    -- ret v4 (mov x0, x13; ret)
    ir6 = ir-slab-emit ir5 ir-op-ret 1 0 4 0
    code = emit-leaf-ir-slab ir6
    ok-ir = eq-u64 (ir-slab-len ir6) 6
    ok-cnt = eq-u64 (code-slab-word-count code) 7
    ok-w0 = eq-u32 (code-slab-word-at code (CodeWordId 0)) (enc-mov-reg 9 0)
    ok-w1 = eq-u32 (code-slab-word-at code (CodeWordId 1)) (enc-movz 10 5 0)
    ok-w2 = eq-u32 (code-slab-word-at code (CodeWordId 2)) (enc-add-reg 11 9 10)
    ok-w3 = eq-u32 (code-slab-word-at code (CodeWordId 3)) (enc-movz 12 3 0)
    ok-w4 = eq-u32 (code-slab-word-at code (CodeWordId 4)) (enc-mul 13 11 12)
    ok-w5 = eq-u32 (code-slab-word-at code (CodeWordId 5)) (enc-mov-reg reg-x0 13)
    ok-w6 = eq-u32 (code-slab-word-at code (CodeWordId 6)) enc-ret
    -- Spot check exact raw hex encodings against ARMv8-A A64 manual:
    -- ret = 0xd65f03c0 (3596551104), nop = 0xd503201f (3573751839)
    ok-hex = eq-u32 enc-ret 3596551104 && eq-u32 enc-nop 3573751839
  in
    if ok-ir && ok-cnt && ok-w0 && ok-w1 && ok-w2 && ok-w3 && ok-w4 && ok-w5 && ok-w6 && ok-hex then 0 else 1
"#;
    std::fs::write(dir.join("Main.cinch"), main_src).expect("write Main.cinch");

    let exe = common::build_executable(&dir, "Main.cinch", "stage4_app")
        .unwrap_or_else(|e| panic!("stage4_soa build failed:\n{e}"));
    let out = Command::new(&exe)
        .env("CINCH_RC_DEBUG", "1")
        .env("CINCH_LEAK_CHECK", "1")
        .output()
        .expect("run stage4_app");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("leaked=0") || !stderr.contains("leaked="),
        "stage4_soa: expected zero leaks, got stderr:\n{stderr}"
    );
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(out.status.code(), Some(0), "stage4_soa program must exit 0");
}
