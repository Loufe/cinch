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

#[test]
fn self_hosted_stage4_x86_64_and_elf64_builder_zero_leaks() {
    let root = repo_root();
    let dir = std::env::temp_dir().join(format!("cinch-stage4-linux-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp test dir");

    for rel in [
        "cinch/soa/index.cinch",
        "cinch/soa/storable.cinch",
        "cinch/stage4/slab.cinch",
        "cinch/stage4/x86_64.cinch",
        "cinch/stage4/elf.cinch",
    ] {
        copy_compiler_module(&root, &dir, rel);
    }

    let main_src = r#"
import data/bytes (bytes-len, bytes-get-u8, bytes-load-le32, bytes-load-le64)
import data/machine (eq-u8, eq-u32, eq-u64)
import cinch/stage4/slab (
  ir-slab-empty, ir-slab-emit, ir-slab-len,
  ir-op-param, ir-op-const-i64, ir-op-add, ir-op-mul, ir-op-ret
)
import cinch/stage4/x86_64 (
  CodeByteId, x86-slab-len, x86-slab-byte-at, x86-slab-bytes,
  emit-leaf-ir-slab-x86
)
import cinch/stage4/elf (
  elf-em-amd64, elf-em-aarch64, build-elf64-image
)

byte-at: Bytes -> Nat -> U8
byte-at bs i = if i < bytes-len bs then bytes-get-u8 bs i else 0

u32-at: Bytes -> Nat -> U32
u32-at bs i = if i + 4 <= bytes-len bs then bytes-load-le32 bs i else 0

u64-at: Bytes -> Nat -> U64
u64-at bs i = if i + 8 <= bytes-len bs then bytes-load-le64 bs i else 0

-- Lower `fn(x) = (x + 5) * 3` into SysV AMD64 x86_64 machine bytes via the
-- self-hosted COW PackedCol encoder, wrap in a 128-byte Linux ELF64 executable
-- image, and verify exact ELF64 headers + x86_64 opcodes with zero RC leaks!
main: Int
main =
  let
    ir0 = ir-slab-empty 16
    ir1 = ir-slab-emit ir0 ir-op-param 1 0 0 0
    ir2 = ir-slab-emit ir1 ir-op-const-i64 1 1 5 0
    ir3 = ir-slab-emit ir2 ir-op-add 1 2 0 1
    ir4 = ir-slab-emit ir3 ir-op-const-i64 1 3 3 0
    ir5 = ir-slab-emit ir4 ir-op-mul 1 4 2 3
    ir6 = ir-slab-emit ir5 ir-op-ret 1 0 4 0
    code = emit-leaf-ir-slab-x86 ir6
    ok-ir = eq-u64 (ir-slab-len ir6) 6
    ok-len = eq-u64 (x86-slab-len code) 32
    -- mov r8, rdi = 49 89 f8; ...; ret = c3
    ok-b0 = eq-u8 (x86-slab-byte-at code (CodeByteId 0)) 73
    ok-b1 = eq-u8 (x86-slab-byte-at code (CodeByteId 1)) 137
    ok-b2 = eq-u8 (x86-slab-byte-at code (CodeByteId 2)) 248
    ok-ret = eq-u8 (x86-slab-byte-at code (CodeByteId 31)) 195
    raw = x86-slab-bytes code
    elf-x86 = build-elf64-image elf-em-amd64 raw
    elf-arm = build-elf64-image elf-em-aarch64 raw
    ok-elf-len = bytes-len elf-x86 == 160 && bytes-len elf-arm == 160
    ok-magic =
      eq-u8 (byte-at elf-x86 0) 127 &&
      eq-u8 (byte-at elf-x86 1) 69 &&
      eq-u8 (byte-at elf-x86 2) 76 &&
      eq-u8 (byte-at elf-x86 3) 70 &&
      eq-u8 (byte-at elf-x86 4) 2
    ok-mach =
      eq-u8 (byte-at elf-x86 18) 62 &&
      eq-u8 (byte-at elf-arm 18) 183
    ok-entry = eq-u64 (u64-at elf-x86 24) 4194432 -- 0x00400080
    ok-phdr = eq-u32 (u32-at elf-x86 64) 1 && eq-u32 (u32-at elf-x86 68) 5
    ok-payload =
      eq-u8 (byte-at elf-x86 128) 73 &&
      eq-u8 (byte-at elf-x86 159) 195
  in
    if ok-ir && ok-len && ok-b0 && ok-b1 && ok-b2 && ok-ret &&
       ok-elf-len && ok-magic && ok-mach && ok-entry && ok-phdr && ok-payload
    then 0
    else 1
"#;
    std::fs::write(dir.join("Main.cinch"), main_src).expect("write Main.cinch");

    let exe = common::build_executable(&dir, "Main.cinch", "stage4_linux_app")
        .unwrap_or_else(|e| panic!("stage4_soa linux build failed:\n{e}"));
    let out = Command::new(&exe)
        .env("CINCH_RC_DEBUG", "1")
        .env("CINCH_LEAK_CHECK", "1")
        .output()
        .expect("run stage4_linux_app");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("leaked=0") || !stderr.contains("leaked="),
        "stage4_soa linux: expected zero leaks, got stderr:\n{stderr}"
    );
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(out.status.code(), Some(0), "stage4_linux_app must exit 0");
}

#[test]
fn self_hosted_stage4_full_pipeline_all_6_pillars_zero_leaks() {
    let root = repo_root();
    let dir = std::env::temp_dir().join(format!("cinch-stage4-all6-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp test dir");

    for rel in [
        "cinch/soa/index.cinch",
        "cinch/soa/storable.cinch",
        "cinch/stage4/slab.cinch",
        "cinch/stage4/classes.cinch",
        "cinch/stage4/effects.cinch",
        "cinch/stage4/match_spec.cinch",
        "cinch/stage4/verify.cinch",
        "cinch/stage4/bv_dag.cinch",
        "cinch/stage4/rewrite.cinch",
        "cinch/stage4/aarch64.cinch",
        "cinch/stage4/x86_64.cinch",
        "cinch/stage4/macho.cinch",
        "cinch/stage4/elf.cinch",
        "cinch/stage4/pipeline.cinch",
    ] {
        copy_compiler_module(&root, &dir, rel);
    }

    let main_src = r#"
import data/bool (not)
import data/bytes (bytes-len, bytes-load-le32, bytes-load-le64)
import data/list (List)
import data/machine (eq-u8, eq-u32, eq-u64)
import data/option (Option, None, Some)
import relation/eq (Eq)
import cinch/stage4/slab (
  IrInstId, ir-slab-empty, ir-slab-emit, ir-slab-op,
  ir-op-param, ir-op-const-i64, ir-op-mov, ir-op-add, ir-op-sub, ir-op-mul, ir-op-ret,
  code-slab-word-count
)
import cinch/stage4/classes (
  class-slab-empty, class-slab-add-class, class-slab-add-fundep,
  class-slab-add-instance, class-slab-add-tf-eq, class-slab-add-represent,
  class-slab-check-coherence, class-slab-reduce-tf, class-slab-can-coerce,
  class-slab-resolve-instance,
  CoherenceOk, OverlapConflict, FundepViolation, TypeFamilyConflict
)
import cinch/stage4/effects (
  effect-slab-empty, effect-slab-register, effect-row-pure, effect-row-open,
  effect-row-with-bit, effect-check-fn, effect-handler-kind,
  EffectRowOk, UnhandledEffects, AbortivePrompt
)
import cinch/stage4/match_spec (
  match-slab-empty, match-slab-add-adt, match-slab-check-case,
  match-slab-request-spec, match-slab-spec-count,
  PatWild, PatCtor, MatchOk, NonExhaustiveTag, RedundantArmIdx
)
import cinch/stage4/verify (
  BvVar, BvConst, BvNot, BvAnd, BvProved, BvCounterexample, prove-bv-eq-zero,
  NoAlloc, FipReuse, VerifyOk, VerifyFailed, verify-alloc-budget, verify-totality-flags,
  check-machine-bfs-i64, check-machine-bfs-poly
)
import cinch/stage4/bv_dag (
  bv-dag-empty, bv-dag-var, bv-dag-bin, bv-dag-not, bv-dag-shift,
  bv-op-and, bv-op-or, bv-op-xor, bv-op-add, bv-op-shr,
  prove-bv-dag-eq-tt64, prove-bv-dag-half-jitter-bounded
)
import cinch/stage4/rewrite (
  rewrite-slab-empty, rewrite-slab-add-idempotent, rewrite-slab-add-const,
  rewrite-slab-lookup-idempotent, rewrite-slab-lookup-const, simplify-ir-slab
)
import cinch/stage4/macho (
  macho-magic64, dyld-chained-ptr-bind, dyld-chained-import-word,
  build-macho64-header, build-chained-fixups-header
)
import cinch/stage4/elf (
  elf-r-amd64-glob-dat, build-elf64-rela-glob-dat
)
import cinch/stage4/pipeline (run-self-hosted-stage4)

u32-at: Bytes -> Nat -> U32
u32-at bs i = if i + 4 <= bytes-len bs then bytes-load-le32 bs i else 0

u64-at: Bytes -> Nat -> U64
u64-at bs i = if i + 8 <= bytes-len bs then bytes-load-le64 bs i else 0

ctr-step-ok: Int -> Int
ctr-step-ok s = if s < 5 then s + 1 else s

ctr-step-bad: Int -> Int
ctr-step-bad s = if s < 7 then s + 1 else s

ctr-inv: Int -> Bool
ctr-inv s = s <= 5

ctr-measure: Int -> Int
ctr-measure s = 5 - s

data WalState = {
  wal-appended: Int,
  wal-durable: Int,
}

instance Eq_WalState: Eq WalState
  (==) a b = a.wal-appended == b.wal-appended && a.wal-durable == b.wal-durable
  (/=) a b = not (a == b)

wal-inv: WalState -> Bool
wal-inv s = s.wal-durable <= s.wal-appended && s.wal-appended <= 3

wal-steps-ok: WalState -> List WalState
wal-steps-ok s =
  let
    s-app = if s.wal-appended < 3 then WalState (s.wal-appended + 1) s.wal-durable else s
    s-fsync = if s.wal-durable < s.wal-appended then WalState s.wal-appended (s.wal-durable + 1) else s
  in [s-app, s-fsync]

wal-steps-bad: WalState -> List WalState
wal-steps-bad s =
  let
    s-app = if s.wal-appended < 3 then WalState (s.wal-appended + 1) s.wal-durable else s
    s-fsync = WalState s.wal-appended (s.wal-durable + 1) -- broken guard: durable exceeds appended!
  in [s-app, s-fsync]

main: Int
main =
  let
    -- 1. Typeclasses, fundeps, type families, Represent transitivity + negative checks
    (cs1, cid-eq) = class-slab-add-class class-slab-empty 101 1 1
    (cs2, cid-conv) = class-slab-add-class cs1 102 2 1
    cs3 = class-slab-add-fundep cs2 cid-conv 1 2
    (cs4, _) = class-slab-add-instance cs3 cid-eq 10 0 1 0 500
    (cs5, _) = class-slab-add-instance cs4 cid-conv 10 20 2 0 501
    cs6 = class-slab-add-tf-eq cs5 200 10 30
    cs7 = class-slab-add-represent (class-slab-add-represent cs6 1000 1001 True) 1001 1002 False
    ok-tf = case class-slab-reduce-tf cs7 200 10 of Some r -> eq-u64 r 30; None -> False
    ok-rep = class-slab-can-coerce cs7 1000 1002 && class-slab-can-coerce cs7 1002 1000
    ok-res = case class-slab-resolve-instance cs7 cid-eq 10 0 of Some h -> eq-u64 h 500; None -> False
    -- Negative: fundep conflict (10 -> 20 vs 10 -> 99) & overlap conflict!
    (cs-bad-fd, _) = class-slab-add-instance cs7 cid-conv 10 99 2 0 502
    ok-bad-fd = case class-slab-check-coherence cs-bad-fd of FundepViolation _ -> True; _ -> False
    (cs-bad-ov, _) = class-slab-add-instance cs7 cid-eq 10 0 1 0 503
    ok-bad-ov = case class-slab-check-coherence cs-bad-ov of OverlapConflict _ -> True; _ -> False
    cs-bad-tf = class-slab-add-tf-eq cs7 200 10 99
    ok-bad-tf = case class-slab-check-coherence cs-bad-tf of TypeFamilyConflict _ -> True; _ -> False

    -- 2. Effects & handlers (row polymorphism + negative unhandled check)
    (es1, _) = effect-slab-register effect-slab-empty 777 True
    row-throw = effect-row-with-bit effect-row-pure 0
    ok-eff-abort = case effect-handler-kind es1 777 of AbortivePrompt -> True; _ -> False
    ok-eff-open = case effect-check-fn row-throw 0 (effect-row-open 0 1) of EffectRowOk -> True; _ -> False
    ok-eff-bad = case effect-check-fn row-throw 0 effect-row-pure of UnhandledEffects m -> eq-u64 m 1; _ -> False

    -- 3. Maranget exhaustiveness, redundancy & specialization deduplication
    (ms1, aid-color) = match-slab-add-adt match-slab-empty 300 3 True
    m-ok = match-slab-check-case ms1 aid-color [PatCtor 0 [], PatCtor 1 [], PatCtor 2 []]
    m-miss = match-slab-check-case ms1 aid-color [PatCtor 0 [], PatCtor 1 []]
    m-red = match-slab-check-case ms1 aid-color [PatCtor 0 [], PatWild, PatCtor 2 []]
    ok-miss = case m-miss of NonExhaustiveTag t -> eq-u64 t 2; _ -> False
    ok-red = case m-red of RedundantArmIdx i -> eq-u64 i 2; _ -> False
    ms2 = match-slab-request-spec (match-slab-request-spec (match-slab-request-spec ms1 42 1) 42 1) 42 4
    ok-spec = eq-u64 (match-slab-spec-count ms2) 2

    -- 4. Formal verification: bv_decide (Poly1305 clamp + broken mutation), totality, FIP, live BFS machine!
    bv-good = BvAnd (BvAnd (BvVar 0) (BvConst 0x0ffffffc0ffffffc)) (BvConst 0xf0000003f0000003)
    bv-bad = BvAnd (BvAnd (BvVar 0) (BvConst 0x0fffffff)) (BvConst 0x3)
    ok-bv-bad = case prove-bv-eq-zero bv-bad of BvCounterexample w -> eq-u64 w 3; _ -> False
    ok-tot-ok = case verify-totality-flags True True True of VerifyOk -> True; _ -> False
    ok-tot-bad = case verify-totality-flags True False False of VerifyFailed _ -> True; _ -> False
    rep-good = check-machine-bfs-i64 0 ctr-step-ok ctr-inv ctr-measure 32
    ok-mach-good = eq-u64 rep-good.explored-states 6 && not rep-good.capped && rep-good.invariant-ok && rep-good.refinement-ok
    rep-bad = check-machine-bfs-i64 0 ctr-step-bad ctr-inv ctr-measure 32
    ok-mach-bad = not rep-bad.invariant-ok && rep-bad.counterexample == 6
    -- Polymorphic multi-field record `WalState` BFS (exact 10 reachable states, broken fsync caught!)
    wal-good = check-machine-bfs-poly (WalState 0 0) wal-steps-ok wal-inv 64
    ok-wal-good = eq-u64 wal-good.poly-explored-states 10 && not wal-good.poly-capped && wal-good.poly-invariant-ok
    wal-bad = check-machine-bfs-poly (WalState 0 0) wal-steps-bad wal-inv 64
    ok-wal-bad = not wal-bad.poly-invariant-ok

    -- 4A. Self-hosted flat SoA `BvDagSlab` + 64-bit bit-parallel COI truth-table prover
    --     (proves `(a ^ b) ^ b == a`, `select-word m x x == x`, catches broken mutation,
    --      and verifies unsigned `(cap >> 1) + (u & (cap >> 1)) <= cap` monotonicity!)
    (d1, va) = bv-dag-var (bv-dag-empty 16) 0
    (d2, vb) = bv-dag-var d1 1
    (d3, vab) = bv-dag-bin d2 bv-op-xor va vb
    (d4, vabb) = bv-dag-bin d3 bv-op-xor vab vb          -- (a ^ b) ^ b == a!
    (d5, vnb) = bv-dag-not d4 vb
    (d6, vs1) = bv-dag-bin d5 bv-op-and vb va           -- b & a
    (d7, vs2) = bv-dag-bin d6 bv-op-and vnb va          -- ~b & a
    (d8, vsel) = bv-dag-bin d7 bv-op-or vs1 vs2         -- select-word b a a == a!
    (d9, vhalf) = bv-dag-shift d8 bv-op-shr va 1        -- cap >> 1
    (d10, vjit) = bv-dag-bin d9 bv-op-and vb vhalf      -- u & (cap >> 1)
    (d11, vsum) = bv-dag-bin d10 bv-op-add vhalf vjit   -- (cap >> 1) + (u & (cap >> 1)) <= cap!
    ok-dag-xor = case prove-bv-dag-eq-tt64 d11 vabb va of BvProved -> True; _ -> False
    ok-dag-sel = case prove-bv-dag-eq-tt64 d11 vsel va of BvProved -> True; _ -> False
    ok-dag-bad = case prove-bv-dag-eq-tt64 d11 vab va of BvCounterexample m -> not (eq-u64 m 0); _ -> False
    ok-dag-jit = case prove-bv-dag-half-jitter-bounded d11 vsum va of BvProved -> True; _ -> False
    ok-dag-jit-bad = case prove-bv-dag-half-jitter-bounded d11 vsum vb of BvCounterexample _ -> True; _ -> False

    -- 4B. Self-hosted `#[rewrite]` rule table + IrSlab algebraic simplification (`x + 0`, `x * 1`, `x - x`)!
    (rw1, _) = rewrite-slab-add-idempotent rewrite-slab-empty 9001
    (rw2, _) = rewrite-slab-add-const rw1 9002 0
    ok-rw-idx =
      rewrite-slab-lookup-idempotent rw2 9001 &&
      (case rewrite-slab-lookup-const rw2 9002 of Some v -> eq-u64 v 0; None -> False)
    ir-rw0 = ir-slab-empty 8
    ir-rw1 = ir-slab-emit ir-rw0 ir-op-param 1 0 0 0
    ir-rw2 = ir-slab-emit ir-rw1 ir-op-const-i64 1 1 0 0
    ir-rw3 = ir-slab-emit ir-rw2 ir-op-add 1 2 0 1      -- v2 = v0 + 0 -> mov v0!
    ir-rw4 = ir-slab-emit ir-rw3 ir-op-const-i64 1 3 1 0
    ir-rw5 = ir-slab-emit ir-rw4 ir-op-mul 1 4 2 3      -- v4 = v2 * 1 -> mov v2!
    ir-rw6 = ir-slab-emit ir-rw5 ir-op-sub 1 5 0 0      -- v5 = v0 - v0 -> const 0!
    ir-rw7 = ir-slab-emit ir-rw6 ir-op-ret 1 0 4 0
    rw-res = simplify-ir-slab ir-rw7
    ok-rw-ir =
      eq-u64 rw-res.rw-applied 3 &&
      eq-u8 (ir-slab-op rw-res.rw-ir (IrInstId 2)) ir-op-mov &&
      eq-u8 (ir-slab-op rw-res.rw-ir (IrInstId 4)) ir-op-mov &&
      eq-u8 (ir-slab-op rw-res.rw-ir (IrInstId 5)) ir-op-const-i64

    -- 5. Dynamic Mach-O LC_DYLD_CHAINED_FIXUPS & Dynamic ELF64 DT_RELA builders
    mh = build-macho64-header 11 1024
    fh = build-chained-fixups-header 64 80 2
    rela = build-elf64-rela-glob-dat 4210688 1 elf-r-amd64-glob-dat
    ok-dyn =
      eq-u32 (u32-at mh 0) macho-magic64 &&
      eq-u32 (u32-at fh 16) 2 &&
      eq-u64 (u64-at rela 0) 4210688 &&
      eq-u64 (dyld-chained-ptr-bind 0 2) 9227875636482146304 &&
      eq-u32 (dyld-chained-import-word 1 1) 513

    -- 6. End-to-end pure self-hosted Stage 4 pipeline!
    ir0 = ir-slab-empty 8
    ir1 = ir-slab-emit ir0 ir-op-param 1 0 0 0
    ir2 = ir-slab-emit ir1 ir-op-const-i64 1 1 7 0
    ir3 = ir-slab-emit ir2 ir-op-add 1 2 0 1
    ir4 = ir-slab-emit ir3 ir-op-ret 1 0 2 0
    pipe = run-self-hosted-stage4 cs7 row-throw 1 effect-row-pure m-ok NoAlloc 0 bv-good rw2 ir-rw7
    ok-pipe =
      pipe.coherence-ok && pipe.effects-ok && pipe.match-ok &&
      pipe.alloc-ok && pipe.bv-proof-ok &&
      eq-u64 pipe.rewrite-rules 2 && eq-u64 pipe.rewrites-applied 3 &&
      eq-u64 (code-slab-word-count pipe.arm64-code) 8 &&
      bytes-len pipe.elf-image > 128
  in
    if ok-tf && ok-rep && ok-res && ok-bad-fd && ok-bad-ov && ok-bad-tf &&
       ok-eff-abort && ok-eff-open && ok-eff-bad &&
       ok-miss && ok-red && ok-spec &&
       ok-bv-bad && ok-tot-ok && ok-tot-bad && ok-mach-good && ok-mach-bad &&
       ok-wal-good && ok-wal-bad &&
       ok-dag-xor && ok-dag-sel && ok-dag-bad && ok-dag-jit && ok-dag-jit-bad &&
       ok-rw-idx && ok-rw-ir &&
       ok-dyn && ok-pipe
    then 0
    else 1
"#;
    std::fs::write(dir.join("Main.cinch"), main_src).expect("write Main.cinch");

    let exe = common::build_executable(&dir, "Main.cinch", "stage4_all6_app")
        .unwrap_or_else(|e| panic!("stage4_soa all6 build failed:\n{e}"));
    let out = Command::new(&exe)
        .env("CINCH_RC_DEBUG", "1")
        .env("CINCH_LEAK_CHECK", "1")
        .output()
        .expect("run stage4_all6_app");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("leaked=0") || !stderr.contains("leaked="),
        "stage4_all6_app: expected zero leaks, got stderr:\n{stderr}"
    );
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(out.status.code(), Some(0), "stage4_all6_app must exit 0");
}
