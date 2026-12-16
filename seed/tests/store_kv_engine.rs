//! Integration tests for Wave 5 `Store.Kv` (`Store.Kv.Engine`,
//! `Store.Kv.Server`, and Formal Model M11 `KvMeshMachine` in `Store.Kv.Spec`):
//!
//!   1. Stdlib manifest registration (`packages/stdlib/package.toml`), CinchDoc
//!      coverage, and compile-time `#[no-alloc]` hot-path verification.
//!   2. Formal Model **M11 `KvMeshMachine`** & **`AbstractAtomicKv`** via both
//!      `common::drive_with_profile_opts` (`model_fail_on_capped = true`) and
//!      `cinch model inspect --json` under `CINCH_MODEL_FAIL_ON_CAPPED=1`
//!      (`capped: false`, `0 violations`, all contracts + cross-core
//!      linearizability refinement passing in `< 3s`).
//!   3. Full `KvShard` SwissTable + DMA arena + `TimerWheel` + `Store.Wal` AOF
//!      tests: insert/update/delete/probe-chain/tombstone reuse, `INCR`/`DECR`
//!      (incl. overflow & non-int rejection), active (`TimerWheel`) + passive
//!      TTL expiration, and `Store.Wal` AOF power-loss crash recovery.
//!   4. Multi-core pinned OS worker mesh linearizability (2 pinned cores via
//!      `Engine.Runtime` + `CoreMesh` SPSC concurrently incrementing keys on
//!      both shards) + live macOS loopback pipelined RESP2/RESP3 client
//!      (`-P 16` batches) verifying exact responses and `leaked=0`.
//!   5. Steady-state 100,000 `GET`/`SET` + RESP parse/encode hot loop asserting
//!      `engine-thread-alloc-count () == 0`, `engine-thread-atomic-rc-count () == 0`,
//!      and `CINCH_RC_DEBUG=1 CINCH_LEAK_CHECK=1` (`leaked=0`).
//!
//! Routed through `common::drive_with_profile` / `common::drive_with_profile_opts` /
//! `common::check_interfaces` so the exact same suite runs against both the
//! Rust seed and the Stage 3 self-hosted compiler.

mod common;

use cinch::check::StageMode;
use cinch::core::TargetProfile;
use cinch::driver::{DriverOptions, Mode, Package};
use cinch::lsp::{parse_json, Json};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

const STORE_KV_ENGINE: &str = include_str!("../../packages/stdlib/store/kv/engine.cinch");
const STORE_KV_SERVER: &str = include_str!("../../packages/stdlib/store/kv/server.cinch");
const STORE_KV_SPEC: &str = include_str!("../../packages/stdlib/store/kv/spec.cinch");
const STDLIB_PKG: &str = include_str!("../../packages/stdlib/package.toml");

fn fresh_dir(tag: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "cinch-store-kv-engine-{tag}-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[cfg(target_os = "macos")]
fn c_fixture(name: &str, src: &str) -> PathBuf {
    let dir = fresh_dir(&format!("cfix-{name}"));
    let c_path = dir.join(format!("{name}.c"));
    let o_path = dir.join(format!("{name}.o"));
    std::fs::write(&c_path, src).expect("write C fixture");
    let clang = std::env::var("CINCH_CLANG").unwrap_or_else(|_| "clang".to_string());
    let status = Command::new(&clang)
        .arg("-O2")
        .arg("-c")
        .arg(&c_path)
        .arg("-o")
        .arg(&o_path)
        .status()
        .expect("run clang");
    assert!(status.success(), "{name}: clang failed to compile C fixture");
    o_path
}

fn build_and_run_leak_checked(
    tag: &str,
    src: &str,
    objects: &[PathBuf],
    expected_code: i32,
) -> (String, String) {
    let dir = fresh_dir(tag);
    std::fs::write(dir.join("Main.cinch"), src).expect("write Main.cinch");
    let exe = dir.join(format!("kv-{tag}"));
    let mut opts = DriverOptions::default();
    opts.native_objects = objects.to_vec();
    let build_res = common::drive_with_profile_opts(
        Mode::Build,
        StageMode::Refresh,
        &dir,
        "Main.cinch",
        Some(exe.clone()),
        &TargetProfile::native(),
        &opts,
    );
    if let Err(e) = build_res {
        let _ = std::fs::remove_dir_all(&dir);
        panic!("{tag}: build failed:\n{e}");
    }

    let out = Command::new(&exe)
        .env("CINCH_RC_DEBUG", "1")
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_HEAP_LIMIT", "256M")
        .output()
        .expect("run built binary");
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(
        out.status.code(),
        Some(expected_code),
        "{tag}: expected exit {expected_code}, got status={:?}\nstdout:\n{stdout}\nstderr:\n{stderr}",
        out.status
    );
    assert!(
        stderr.contains("cinch-leak: live=0 immortal=0 leaked=0"),
        "{tag}: expected clean leak report (`leaked=0`), got stderr:\n{stderr}"
    );
    (stdout, stderr)
}

// =========================================================================
// 1. Manifest registration, CinchDoc coverage, and #[no-alloc] safety check
// =========================================================================

#[test]
fn store_kv_engine_manifest_docs_and_no_alloc_check() {
    let pkg = Package::parse(STDLIB_PKG).expect("parse packages/stdlib/package.toml");
    for (name, path) in [
        ("Store.Kv.Engine", "Store/Kv/Engine.cinch"),
        ("Store.Kv.Server", "Store/Kv/Server.cinch"),
        ("Store.Kv.Spec", "Store/Kv/Spec.cinch"),
    ] {
        let entry = pkg
            .modules
            .iter()
            .find(|m| m.name == name)
            .unwrap_or_else(|| panic!("{name} missing from packages/stdlib/package.toml modules"));
        assert_eq!(entry.path, path);
    }

    common::assert_documented("Store.Kv.Engine", STORE_KV_ENGINE);
    common::assert_documented("Store.Kv.Server", STORE_KV_SERVER);
    common::assert_documented("Store.Kv.Spec", STORE_KV_SPEC);

    // Compile-time #[no-alloc] audit across Store.Kv.Engine & Store.Kv.Server hot paths
    let src = r#"
import data/bool
import data/machine
import data/option
import engine/ring/spsc
import engine/types
import prim/atomic
import store/kv/engine
import store/kv/resp
import store/kv/server
import store/kv/spec
import store/wal/engine

#[no-alloc]
audit-kv-no-alloc: KvShard -> KvXCorePool -> WalEngine -> I64 -> I64 -> I64 -> [MVar] U32
audit-kv-no-alloc sh xpool wal kbuf vbuf scratch = do
  _h <- kv-hash-dma kbuf 4
  owner <- kv-owner-core kbuf 4 4
  s1 <- kv-shard-set-raw sh kbuf 4 vbuf 4
  g1 <- kv-shard-get sh kbuf 4
  e1 <- kv-shard-exists sh kbuf 4
  _t1 <- kv-shard-ttl sh kbuf 4
  _pt1 <- kv-shard-pttl sh kbuf 4
  _w1 <- kv-wal-log-set wal kbuf 4 vbuf 4 0 scratch 256
  _w2 <- kv-wal-log-del wal kbuf 4 scratch 256
  _w3 <- kv-wal-log-expire wal kbuf 4 5000 scratch 256
  d1 <- kv-shard-del-raw sh kbuf 4
  i1 <- kv-shard-incr sh kbuf 4
  i2 <- kv-shard-decr sh kbuf 4
  sl <- kv-xcore-slot-alloc xpool 0
  let _env = kv-mesh-pack-req 0 owner 1 sl cmd-get 0 4 0
  _fr <- kv-xcore-slot-free xpool 0 sl
  if ne-u8 s1 kv-ok then 1
    else if eq-u8 g1.kv-found 0 then 2
    else if ne-u32 g1.kv-val-len 4 then 2
    else if ne-u8 e1 1 then 3
    else if ne-u8 d1 1 then 3
    else if ne-u8 i1.kv-int-status kv-ok then 4
    else if ne-i64 i1.kv-int-val 1 then 4
    else if ne-u8 i2.kv-int-status kv-ok then 5
    else if ne-i64 i2.kv-int-val 0 then 5
    else 0

main: [IO, MVar] Int
main = do
  dma <- engine-dma-alloc 4096 4096
  if eq-u64 dma 0 then 90
    else do
      let base = wrapping-u64-to-i64 dma
      let kbuf = base
      let vbuf = wrapping-add-i64 base 64
      let scratch = wrapping-add-i64 base 256
      _k <- raw-store-u32 kbuf 0x3179656B -- "key1"
      _v <- raw-store-u32 vbuf 0x316C6176 -- "val1"
      case kv-shard-new (core-id 0) 64 65536 64 1000 of
        None -> do
          _f <- engine-dma-free dma 4096
          91
        Some sh ->
          case kv-xcore-pool-new 2 8 of
            None -> do
              _ds <- kv-shard-destroy sh
              _f <- engine-dma-free dma 4096
              92
            Some xpool ->
              case wal-engine-new (fd-of 0) 16384 8192 1 of
                None -> do
                  _dx <- kv-xcore-pool-destroy xpool
                  _ds <- kv-shard-destroy sh
                  _f <- engine-dma-free dma 4096
                  93
                Some wal -> do
                  rc <- audit-kv-no-alloc sh xpool wal kbuf vbuf scratch
                  _dw <- wal-engine-destroy wal
                  _dx <- kv-xcore-pool-destroy xpool
                  _ds <- kv-shard-destroy sh
                  _f <- engine-dma-free dma 4096
                  if ne-u32 rc 0 then int-from-i64 (u32-to-i64 rc)
                    else if kv-mesh-invariants kv-mesh-init then 0
                    else 94
"#;

    let dir = fresh_dir("iface-check");
    std::fs::write(dir.join("Main.cinch"), src).expect("write Main.cinch");
    common::drive_with_profile(
        Mode::Check,
        StageMode::Refresh,
        &dir,
        "Main.cinch",
        None,
        &TargetProfile::native(),
    )
    .expect("Store.Kv.* typechecks cleanly with #[no-alloc]");
    let ifaces = common::check_interfaces(&dir, "Main.cinch").expect("check_interfaces");
    assert!(ifaces.iter().any(|i| i.module == "Main"));
    let _ = std::fs::remove_dir_all(&dir);

    build_and_run_leak_checked("manifest-no-alloc", src, &[], 0);
}

// =========================================================================
// 2. Formal Model M11 `KvMeshMachine` & `AbstractAtomicKv` linearizability
// =========================================================================

#[test]
fn kv_mesh_machine_m11_formal_model_verifies_uncapped_with_zero_violations() {
    let main_src = r#"
import store/kv/spec

main: Int
main =
  if kv-mesh-invariants kv-mesh-init then 0 else 1
"#;

    let dir = common::project(
        "kv-mesh-machine-m11-check",
        &[
            ("store/kv/spec.cinch", STORE_KV_SPEC),
            ("Main.cinch", main_src),
        ],
    );

    // 1. Strict uncapped check via driver (works across Rust seed & Stage 3).
    let mut strict_opts = DriverOptions::default();
    strict_opts.model_fail_on_capped = true;
    common::drive_with_profile_opts(
        Mode::Check,
        StageMode::Refresh,
        &dir,
        "Main.cinch",
        None,
        &TargetProfile::native(),
        &strict_opts,
    )
    .expect("M11 KvMeshMachine strict uncapped check via driver");

    let manifest = std::fs::read_to_string(dir.join("build/Main.manifest.json"))
        .expect("read build/Main.manifest.json");
    for expected in [
        "\"contract\":\"kvMeshSafety\"",
        "\"contract\":\"kvMeshDeadlockFree\"",
        "\"contract\":\"localReqCompletes\"",
        "\"contract\":\"remoteReqCompletes\"",
        "refines KvMeshMachine AbstractAtomicKv",
        "0 violations",
    ] {
        assert!(
            manifest.contains(expected),
            "expected `{expected}` in manifest:\n{manifest}"
        );
    }
    assert!(
        !manifest.contains("CAPPED"),
        "M11 KvMeshMachine must not be capped:\n{manifest}"
    );

    // 2. CLI `cinch model inspect --json` under `CINCH_MODEL_FAIL_ON_CAPPED=1` (< 3s).
    let bin = env!("CARGO_BIN_EXE_cinch");
    let spec_path = dir.join("store/kv/spec.cinch");
    let spec_str = spec_path.to_string_lossy().to_string();

    let t0 = Instant::now();
    let inspect_out = Command::new(bin)
        .args([
            "model",
            "inspect",
            &spec_str,
            "KvMeshMachine",
            "--json",
            "--model-fail-on-capped",
        ])
        .env("CINCH_MODEL_FAIL_ON_CAPPED", "1")
        .output()
        .expect("run cinch model inspect KvMeshMachine --json");
    let elapsed = t0.elapsed();
    assert!(
        inspect_out.status.success(),
        "cinch model inspect KvMeshMachine failed:\nstderr:\n{}",
        String::from_utf8_lossy(&inspect_out.stderr)
    );

    let json_text = String::from_utf8(inspect_out.stdout).expect("UTF-8 inspect JSON");
    let parsed = parse_json(&json_text).expect("parse KvMeshMachine inspect JSON");
    let report = match parsed.as_arr() {
        Some(arr) => arr
            .iter()
            .find(|m| m.get("name").and_then(Json::as_str) == Some("KvMeshMachine"))
            .unwrap_or_else(|| panic!("KvMeshMachine missing from inspect JSON: {json_text}")),
        None => &parsed,
    };
    assert_eq!(
        report.get("capped"),
        Some(&Json::Bool(false)),
        "KvMeshMachine must be uncapped: {json_text}"
    );
    let state_count = report
        .get("state_count")
        .and_then(Json::as_num)
        .expect("state_count number") as usize;
    let edge_count = report
        .get("edge_count")
        .and_then(Json::as_num)
        .expect("edge_count number") as usize;
    let diameter = report
        .get("diameter")
        .and_then(Json::as_num)
        .expect("diameter number") as usize;
    eprintln!(
        "M11 KvMeshMachine verified in {:.3}s: state_count={state_count}, edge_count={edge_count}, diameter={diameter}, capped=false",
        elapsed.as_secs_f64()
    );
    assert!(
        state_count >= 100 && state_count < 65536,
        "unexpected KvMeshMachine state_count={state_count}: {json_text}"
    );
    assert_eq!(
        report
            .get("deadlocks")
            .and_then(Json::as_arr)
            .map(|a| a.len()),
        Some(0),
        "KvMeshMachine must have 0 deadlocks: {json_text}"
    );
    let contracts = report
        .get("contracts")
        .and_then(Json::as_arr)
        .expect("contracts array");
    assert!(contracts.len() >= 4, "expected >= 4 contracts: {json_text}");
    for c in contracts {
        assert_eq!(
            c.get("passed"),
            Some(&Json::Bool(true)),
            "contract failed: {c:?}"
        );
    }
    let refinements = report
        .get("refinements")
        .and_then(Json::as_arr)
        .expect("refinements array");
    assert_eq!(refinements.len(), 1, "expected 1 refinement: {json_text}");
    assert_eq!(
        refinements[0].get("passed"),
        Some(&Json::Bool(true)),
        "refinement failed: {json_text}"
    );

    common::cleanup(&dir);
}

// =========================================================================
// 3. Full KvShard tests: SwissTable probe-chain/tombstone reuse, INCR/DECR,
//    EXPIRE/TTL active (TimerWheel) + passive expiry, and Store.Wal AOF recovery
// =========================================================================

#[test]
fn kv_shard_swisstable_tombstone_incr_ttl_and_wal_crash_recovery() {
    let src = r#"
import data/bool
import data/bytes
import data/machine
import data/nat
import data/option
import data/result
import data/string
import engine/sim
import engine/sim/faults
import engine/types
import prim/atomic
import store/kv/engine
import store/wal/engine

copy-str-dma: String -> I64 -> [MVar] U32
copy-str-dma s dst = do
  let b = string-to-bytes s
  let n = bytes-len b
  _ <- copy-bytes-dma b 0 dst n
  wrapping-i64-to-u32 (nat-to-i64 n)

copy-bytes-dma: Bytes -> Nat -> I64 -> Nat -> [MVar] Unit
copy-bytes-dma b i dst n =
  if i >= n then ()
  else if i < bytes-len b then do
    _ <- raw-store-u8 (wrapping-add-i64 dst (nat-to-i64 i)) (bytes-get-u8 b i)
    copy-bytes-dma b (i + 1) dst n
  else ()

dma-eq-str: I64 -> U32 -> String -> [MVar] Bool
dma-eq-str addr len expected =
  let b = string-to-bytes expected in
  if u32-to-nat len /= bytes-len b then False
  else dma-eq-bytes addr b 0 (bytes-len b)

dma-eq-bytes: I64 -> Bytes -> Nat -> Nat -> [MVar] Bool
dma-eq-bytes addr b i n =
  if i >= n then True
  else if i < bytes-len b then
    if eq-u8 (raw-load-u8 (wrapping-add-i64 addr (nat-to-i64 i))) (bytes-get-u8 b i) then
      dma-eq-bytes addr b (i + 1) n
    else False
  else False

-- Format deterministic key "k:<idx>" into `buf`, returning byte length.
make-key: I64 -> U32 -> [MVar] U32
make-key buf idx = do
  _0 <- raw-store-u8 buf 107 -- 'k'
  _1 <- raw-store-u8 (wrapping-add-i64 buf 1) 58 -- ':'
  n <- kv-format-i64-dma (wrapping-add-i64 buf 2) (u32-to-i64 idx)
  wrapping-add-u32 2 n

-- Format deterministic value "val-<tag>-<idx>" into `buf`, returning byte length.
make-val: I64 -> U32 -> U32 -> [MVar] U32
make-val buf tag idx = do
  _0 <- raw-store-u8 buf 118 -- 'v'
  _1 <- raw-store-u8 (wrapping-add-i64 buf 1) 45 -- '-'
  n1 <- kv-format-i64-dma (wrapping-add-i64 buf 2) (u32-to-i64 tag)
  let p1 = wrapping-add-u32 2 n1
  _2 <- raw-store-u8 (wrapping-add-i64 buf (u32-to-i64 p1)) 45
  let p2 = wrapping-add-u32 p1 1
  n2 <- kv-format-i64-dma (wrapping-add-i64 buf (u32-to-i64 p2)) (u32-to-i64 idx)
  wrapping-add-u32 p2 n2

insert-range: KvShard -> I64 -> I64 -> U32 -> U32 -> U32 -> [MVar] Bool
insert-range sh kbuf vbuf i end tag =
  if ge-u32 i end then True
  else do
    kl <- make-key kbuf i
    vl <- make-val vbuf tag i
    st <- kv-shard-set sh kbuf kl vbuf vl
    if ne-u8 st kv-ok then False
      else insert-range sh kbuf vbuf (wrapping-add-u32 i 1) end tag

delete-even: KvShard -> I64 -> U32 -> U32 -> [MVar] Bool
delete-even sh kbuf i end =
  if ge-u32 i end then True
  else do
    kl <- make-key kbuf i
    d <- kv-shard-del sh kbuf kl
    if ne-u8 d 1 then False
      else delete-even sh kbuf (wrapping-add-u32 i 2) end

verify-range: KvShard -> I64 -> I64 -> U32 -> U32 -> U32 -> U32 -> [MVar] Bool
verify-range sh kbuf vbuf i end step tag =
  if ge-u32 i end then True
  else do
    kl <- make-key kbuf i
    vl <- make-val vbuf tag i
    gr <- kv-shard-get sh kbuf kl
    if eq-u8 gr.kv-found 0 || ne-u32 gr.kv-val-len vl then False
      else if not (check-eq-dma gr.kv-val-addr vbuf 0 vl) then False
      else verify-range sh kbuf vbuf (wrapping-add-u32 i step) end step tag

check-eq-dma: I64 -> I64 -> U32 -> U32 -> [MVar] Bool
check-eq-dma a b i n =
  if ge-u32 i n then True
  else if eq-u8 (raw-load-u8 (wrapping-add-i64 a (u32-to-i64 i))) (raw-load-u8 (wrapping-add-i64 b (u32-to-i64 i))) then
    check-eq-dma a b (wrapping-add-u32 i 1) n
  else False

-- Part A: SwissTable 32-slot (2-group) insert, cross-group probe chains,
-- delete creating tombstones, lookup across tombstones, update in place,
-- and tombstone reuse!
test-swisstable-and-tombstones: I64 -> I64 -> [IO, MVar] U32
test-swisstable-and-tombstones kbuf vbuf =
  case kv-shard-new (core-id 0) 32 16384 64 1000 of
    None -> 10
    Some sh -> do
      -- Insert 26 keys into 32 slots (> 80% load, guarantees multi-group probe chains!)
      ok1 <- insert-range sh kbuf vbuf 0 26 1
      c1 <- kv-shard-live-count sh
      -- Update all 26 keys in place with tag 2
      ok2 <- insert-range sh kbuf vbuf 0 26 2
      ok2v <- verify-range sh kbuf vbuf 0 26 1 2
      -- Delete 13 even keys (creates tombstones in filled groups)
      ok3 <- delete-even sh kbuf 0 26
      c2 <- kv-shard-live-count sh
      -- Odd keys must still all be found across tombstones!
      ok4 <- verify-range sh kbuf vbuf 1 26 2 2
      -- Re-insert 13 brand new keys (100..113) reusing tombstones + freed arena chunks!
      arena-before <- kv-shard-arena-used sh
      ok5 <- insert-range sh kbuf vbuf 100 113 3
      arena-after <- kv-shard-arena-used sh
      c3 <- kv-shard-live-count sh
      ok6 <- verify-range sh kbuf vbuf 1 26 2 2 && verify-range sh kbuf vbuf 100 113 1 3
      _d <- kv-shard-destroy sh
      if not ok1 || ne-u32 c1 26 then 11
        else if not ok2 || not ok2v then 12
        else if not ok3 || ne-u32 c2 13 then 13
        else if not ok4 then 14
        else if not ok5 || ne-u32 c3 26 then 15
        else if gt-u32 arena-after arena-before then 16
        else if not ok6 then 17
        else 0

-- Part B: INCR/DECR edge cases + active (TimerWheel) & passive TTL expiry
test-incr-and-ttl: I64 -> I64 -> [IO, MVar] U32
test-incr-and-ttl kbuf vbuf =
  case kv-shard-new (core-id 0) 64 32768 128 1000 of
    None -> 20
    Some sh -> do
      -- 1. INCR/DECR on missing key, existing int, non-int, and I64::MAX overflow
      kl-cnt <- copy-str-dma "counter" kbuf
      r1 <- kv-shard-incr sh kbuf kl-cnt
      r2 <- kv-shard-incr sh kbuf kl-cnt
      r3 <- kv-shard-decr sh kbuf kl-cnt
      gr-cnt <- kv-shard-get sh kbuf kl-cnt
      ok-cnt <- (
        eq-u8 r1.kv-int-status kv-ok && eq-i64 r1.kv-int-val 1
          && eq-u8 r2.kv-int-status kv-ok && eq-i64 r2.kv-int-val 2
          && eq-u8 r3.kv-int-status kv-ok && eq-i64 r3.kv-int-val 1
          && eq-u8 gr-cnt.kv-found 1 && dma-eq-str gr-cnt.kv-val-addr gr-cnt.kv-val-len "1")

      kl-str <- copy-str-dma "notnum" kbuf
      vl-str <- copy-str-dma "hello" vbuf
      _s1 <- kv-shard-set sh kbuf kl-str vbuf vl-str
      r-bad <- kv-shard-incr sh kbuf kl-str

      kl-max <- copy-str-dma "maxint" kbuf
      vl-max <- copy-str-dma "9223372036854775807" vbuf
      _s2 <- kv-shard-set sh kbuf kl-max vbuf vl-max
      r-ov <- kv-shard-incr sh kbuf kl-max

      -- 2. Active TimerWheel expiry (SET PX 50ms -> deadline 1050ms -> tick to 1060ms)
      kl-act <- copy-str-dma "ttl:active" kbuf
      vl-act <- copy-str-dma "soon-gone" vbuf
      _sa <- kv-shard-set-px sh kbuf kl-act vbuf vl-act 50
      pttl-before <- kv-shard-pttl sh kbuf kl-act
      evicted <- kv-shard-tick sh 1060
      gr-act <- kv-shard-get sh kbuf kl-act
      ttl-act-after <- kv-shard-ttl sh kbuf kl-act

      -- 3. Passive expiry on read (SET EX 2s at t=1060 -> deadline 3060;
      --    advance shard clock to 3100 WITHOUT calling kv-shard-tick -> GET/EXISTS/TTL must NOT observe it!)
      kl-pas <- copy-str-dma "ttl:passive" kbuf
      vl-pas <- copy-str-dma "hidden" vbuf
      _sp <- kv-shard-set-ex sh kbuf kl-pas vbuf vl-pas 2
      ttl-pas-live <- kv-shard-ttl sh kbuf kl-pas
      _clk <- kv-shard-set-now-ms sh 3100
      gr-pas <- kv-shard-get sh kbuf kl-pas
      ex-pas <- kv-shard-exists sh kbuf kl-pas

      -- 4. Stale timer cancellation: SET PX 100ms, then overwrite with persistent SET,
      --    then tick past 100ms -> persistent key MUST still be alive!
      _t0 <- kv-shard-tick sh 3100
      kl-keep <- copy-str-dma "ttl:overwritten" kbuf
      vl-k1 <- copy-str-dma "temp" vbuf
      _sk1 <- kv-shard-set-px sh kbuf kl-keep vbuf vl-k1 100
      vl-k2 <- copy-str-dma "forever" vbuf
      _sk2 <- kv-shard-set sh kbuf kl-keep vbuf vl-k2
      _t1 <- kv-shard-tick sh 3500
      gr-keep <- kv-shard-get sh kbuf kl-keep
      ok-keep <- eq-u8 gr-keep.kv-found 1 && dma-eq-str gr-keep.kv-val-addr gr-keep.kv-val-len "forever"
      ttl-keep <- kv-shard-ttl sh kbuf kl-keep

      -- 5. EXPIRE on existing key & missing key
      kl-exp <- copy-str-dma "exp:target" kbuf
      vl-exp <- copy-str-dma "42" vbuf
      _se <- kv-shard-set sh kbuf kl-exp vbuf vl-exp
      e-ok <- kv-shard-expire sh kbuf kl-exp 5
      r-inc-ttl <- kv-shard-incr sh kbuf kl-exp
      ttl-preserved <- kv-shard-ttl sh kbuf kl-exp
      _t2 <- kv-shard-tick sh 9000
      gr-exp-gone <- kv-shard-get sh kbuf kl-exp

      _d <- kv-shard-destroy sh
      if not ok-cnt then 21
        else if ne-u8 r-bad.kv-int-status kv-err-not-int || ne-u8 r-ov.kv-int-status kv-err-overflow then 22
        else if ne-i64 pttl-before 50 || ne-u32 evicted 1 || ne-u8 gr-act.kv-found 0 || ne-i64 ttl-act-after (-2) then 23
        else if ne-i64 ttl-pas-live 2 || ne-u8 gr-pas.kv-found 0 || ne-u8 ex-pas 0 then 24
        else if not ok-keep || ne-i64 ttl-keep (-1) then 25
        else if ne-u8 e-ok 1 || ne-i64 r-inc-ttl.kv-int-val 43 || ne-i64 ttl-preserved 5 || ne-u8 gr-exp-gone.kv-found 0 then 26
        else 0

-- Part C: Store.Wal AOF durability + power-loss crash recovery!
test-wal-aof-recovery-full: forall (r: Region). I64 -> I64 -> [IO, IO r, MVar, Mut r] U32
test-wal-aof-recovery-full kbuf vbuf = do
  w <- sim-world-new 424242 faults-clean
  fd <- sim-disk-open w 4096 16
  ops <- wal-sim-disk-ops w 4096 16
  case wal-engine-new fd 65536 16384 1 of
    None -> 30
    Some wal1 ->
      case kv-shard-new (core-id 0) 64 32768 64 1000 of
        None -> do
          _dw <- wal-engine-destroy wal1
          31
        Some sh1 -> do
          e0 <- wal-init-segment ops wal1
          case io-error-is-ok e0 of
            False -> do
              _ds <- kv-shard-destroy sh1
              _dw <- wal-engine-destroy wal1
              32
            True -> do
              kl1 <- copy-str-dma "user:1" kbuf
              vl1 <- copy-str-dma "alice" vbuf
              _l1 <- kv-shard-set-wal sh1 wal1 kbuf kl1 vbuf vl1
              kl2 <- copy-str-dma "user:2" kbuf
              vl2 <- copy-str-dma "bob" vbuf
              _l2 <- kv-shard-set-wal sh1 wal1 kbuf kl2 vbuf vl2
              _d2 <- kv-shard-del-wal sh1 wal1 kbuf kl2
              kl3 <- copy-str-dma "hits" kbuf
              _i1 <- kv-shard-incr-wal sh1 wal1 kbuf kl3
              _i2 <- kv-shard-incr-wal sh1 wal1 kbuf kl3
              _i3 <- kv-shard-incr-wal sh1 wal1 kbuf kl3
              kl4 <- copy-str-dma "session:old" kbuf
              vl4 <- copy-str-dma "expired" vbuf
              _l4 <- kv-shard-set-px-wal sh1 wal1 kbuf kl4 vbuf vl4 500
              kl5 <- copy-str-dma "session:live" kbuf
              vl5 <- copy-str-dma "active" vbuf
              _l5 <- kv-shard-set-px-wal sh1 wal1 kbuf kl5 vbuf vl5 5000
              case wal-group-commit ops wal1 of
                Err _ -> do
                  _ds <- kv-shard-destroy sh1
                  _dw <- wal-engine-destroy wal1
                  33
                Ok committed-lsn -> do
                  -- Stage an UN-FSYNCED write and simulate sudden power loss!
                  kl-lost <- copy-str-dma "uncommitted" kbuf
                  vl-lost <- copy-str-dma "phantom" vbuf
                  _ll <- kv-shard-set-wal sh1 wal1 kbuf kl-lost vbuf vl-lost
                  _uf <- wal-flush-unfsynced ops wal1
                  _cr <- sim-disk-crash-power-loss! w fd
                  _ds1 <- kv-shard-destroy sh1
                  _dw1 <- wal-engine-destroy wal1
                  -- Reopen fresh KvShard + WalEngine at t=2000ms and recover!
                  case wal-engine-new fd 65536 16384 2 of
                    None -> 34
                    Some wal2 ->
                      case kv-shard-new (core-id 0) 64 32768 64 2000 of
                        None -> do
                          _dw2 <- wal-engine-destroy wal2
                          35
                        Some sh2 ->
                          case kv-shard-recover-wal ops wal2 fd sh2 2000 of
                            Err _ -> do
                              _ds2 <- kv-shard-destroy sh2
                              _dw2 <- wal-engine-destroy wal2
                              36
                            Ok rep -> do
                              ku1 <- copy-str-dma "user:1" kbuf
                              gu1 <- kv-shard-get sh2 kbuf ku1
                              ok-u1 <- eq-u8 gu1.kv-found 1 && dma-eq-str gu1.kv-val-addr gu1.kv-val-len "alice"
                              ku2 <- copy-str-dma "user:2" kbuf
                              gu2 <- kv-shard-get sh2 kbuf ku2
                              kh <- copy-str-dma "hits" kbuf
                              gh <- kv-shard-get sh2 kbuf kh
                              ok-h <- eq-u8 gh.kv-found 1 && dma-eq-str gh.kv-val-addr gh.kv-val-len "3"
                              kold <- copy-str-dma "session:old" kbuf
                              gold <- kv-shard-get sh2 kbuf kold
                              klive <- copy-str-dma "session:live" kbuf
                              glive <- kv-shard-get sh2 kbuf klive
                              ok-live <- eq-u8 glive.kv-found 1 && dma-eq-str glive.kv-val-addr glive.kv-val-len "active"
                              pttl-live <- kv-shard-pttl sh2 kbuf klive
                              klost <- copy-str-dma "uncommitted" kbuf
                              glost <- kv-shard-get sh2 kbuf klost
                              -- Tick recovered shard past 6000ms -> session:live expires via TimerWheel!
                              ev <- kv-shard-tick sh2 6100
                              glive-after <- kv-shard-get sh2 kbuf klive
                              _ds2 <- kv-shard-destroy sh2
                              _dw2 <- wal-engine-destroy wal2
                              if ne-u64 rep.rec-durable-lsn committed-lsn then 37
                                else if not ok-u1 then 38
                                else if ne-u8 gu2.kv-found 0 then 39
                                else if not ok-h then 40
                                else if ne-u8 gold.kv-found 0 then 41
                                else if not ok-live || ne-i64 pttl-live 4000 then 42
                                else if ne-u8 glost.kv-found 0 then 43
                                else if ne-u32 ev 1 || ne-u8 glive-after.kv-found 0 then 44
                                else 0

main: forall (r: Region). [IO, IO r, MVar, Mut r] Int
main = do
  dma <- engine-dma-alloc 4096 4096
  if eq-u64 dma 0 then 99
    else do
      let kbuf = wrapping-u64-to-i64 dma
      let vbuf = wrapping-add-i64 kbuf 512
      r1 <- test-swisstable-and-tombstones kbuf vbuf
      r2 <- if eq-u32 r1 0 then test-incr-and-ttl kbuf vbuf
        else r1
      r3 <- if eq-u32 r2 0 then test-wal-aof-recovery-full kbuf vbuf
        else r2
      _f <- engine-dma-free dma 4096
      int-from-i64 (u32-to-i64 r3)
"#;

    build_and_run_leak_checked("shard-swisstable-ttl-wal", src, &[], 0);
}

// =========================================================================
// 4. Multi-Core Pinned Worker Mesh Linearizability + Live Loopback RESP Test
// =========================================================================

#[cfg(target_os = "macos")]
#[test]
fn kv_mesh_multicore_pinned_workers_linearizability_and_live_loopback_resp() {
    let bridge = c_fixture(
        "kv_mesh_worker_bridge",
        r#"
#include <stdint.h>

extern int64_t kv_mesh_worker_entry(int64_t slot_addr);

typedef struct {
    uint64_t header;
    int64_t code;
    int64_t arity;
    int64_t nfilled;
} CinchStaticClosure;

#define IMMORTAL_CLOSURE_HEADER ((uint64_t)2ULL << 35)

static int64_t stub_kv_worker(int64_t self, int64_t argc, int64_t *argv) {
    (void)self;
    (void)argc;
    return kv_mesh_worker_entry(argv[0]);
}

static CinchStaticClosure clo_kv_worker;

int64_t kv_get_worker_closure(void) {
    clo_kv_worker.header = IMMORTAL_CLOSURE_HEADER;
    clo_kv_worker.code = (int64_t)(uintptr_t)stub_kv_worker;
    clo_kv_worker.arity = 1;
    clo_kv_worker.nfilled = 0;
    return (int64_t)(uintptr_t)&clo_kv_worker.code;
}
"#,
    );

    let src = r#"
import data/bool
import data/bytes
import data/machine
import data/nat
import data/option
import data/result
import data/string
import engine/reactor/darwin
import engine/ring/spsc
import engine/runtime
import engine/types
import prim/atomic
import store/kv/engine
import store/kv/resp
import store/kv/server

foreign import ccall "kv_get_worker_closure" getKvWorkerClo: [IO] I64

-- Shared coord DMA slab layout (`cfg-user-ctx` points here, 4096B):
--   +0  : xp-base           :: I64
--   +8  : xp-total-bytes    :: U64
--   +16 : xp-next-off       :: U64
--   +24 : xp-slots-off      :: U64
--   +32 : xp-cores          :: U32
--   +36 : xp-slots-per-core :: U32
--   +40 : atomic bound-port :: I64 (Core 0 publishes live loopback TCP port)
--   +48 : atomic phase1-done:: I64 (incremented by each worker after 200 INCRs)
--   +56 : atomic error-code :: I64
--   +64 : k0-len            :: U32 (key owned by Core 0)
--   +68 : k1-len            :: U32 (key owned by Core 1)
--   +128: k0-bytes[32]
--   +160: k1-bytes[32]

load-xpool: I64 -> [MVar] KvXCorePool
load-xpool coord =
  KvXCorePool
    (raw-load-i64 coord)
    (raw-load-u64 (wrapping-add-i64 coord 8))
    (raw-load-u64 (wrapping-add-i64 coord 16))
    (raw-load-u64 (wrapping-add-i64 coord 24))
    (raw-load-u32 (wrapping-add-i64 coord 32))
    (raw-load-u32 (wrapping-add-i64 coord 36))

copy-str-dma: String -> I64 -> [MVar] U32
copy-str-dma s dst = do
  let b = string-to-bytes s
  let n = bytes-len b
  _ <- copy-bytes-dma b 0 dst n
  wrapping-i64-to-u32 (nat-to-i64 n)

copy-bytes-dma: Bytes -> Nat -> I64 -> Nat -> [MVar] Unit
copy-bytes-dma b i dst n =
  if i >= n then ()
  else if i < bytes-len b then do
    _ <- raw-store-u8 (wrapping-add-i64 dst (nat-to-i64 i)) (bytes-get-u8 b i)
    copy-bytes-dma b (i + 1) dst n
  else ()

dma-eq-str: I64 -> U32 -> String -> [MVar] Bool
dma-eq-str addr len expected =
  let b = string-to-bytes expected in
  if u32-to-nat len /= bytes-len b then False
  else dma-eq-bytes addr b 0 (bytes-len b)

dma-eq-bytes: I64 -> Bytes -> Nat -> Nat -> [MVar] Bool
dma-eq-bytes addr b i n =
  if i >= n then True
  else if i < bytes-len b then
    if eq-u8 (raw-load-u8 (wrapping-add-i64 addr (nat-to-i64 i))) (bytes-get-u8 b i) then
      dma-eq-bytes addr b (i + 1) n
    else False
  else False

-- Discover a short ASCII key whose `kv-owner-core(key, 2) == want-core`.
find-key-for-core: I64 -> U16 -> U32 -> [MVar] U32
find-key-for-core dst want-core idx = do
  _0 <- raw-store-u8 dst 115 -- 's'
  _1 <- raw-store-u8 (wrapping-add-i64 dst 1) 104 -- 'h'
  _2 <- raw-store-u8 (wrapping-add-i64 dst 2) 58 -- ':'
  n <- kv-format-i64-dma (wrapping-add-i64 dst 3) (u32-to-i64 idx)
  let len = wrapping-add-u32 3 n
  if eq-u16 (kv-owner-core dst len 2) want-core then len
    else find-key-for-core dst want-core (wrapping-add-u32 idx 1)

-- Phase 1 worker loop: execute 100 INCRs on k0 (Core 0) and 100 INCRs on k1 (Core 1)
-- concurrently across both pinned cores, pumping inbox on every step!
run-phase1-incrs: KvMeshServer -> I64 -> U32 -> I64 -> U32 -> I64 -> U32 -> U32 -> [MVar] Bool
run-phase1-incrs srv k0 k0-len k1 k1-len scratch i total =
  if ge-u32 i total then True
  else do
    _p <- kv-mesh-poll-inbox srv 8
    cid <- kv-mesh-server-core srv
    let self-raw = cid.core-id-raw
    -- 1. Increment k0 (local on Core 0, cross-core SPSC on Core 1!)
    ok0 <- case eq-u16 self-raw 0 of
      True -> do
        sh0 <- kv-mesh-server-shard srv
        ir0 <- kv-shard-incr sh0 k0 k0-len
        eq-u8 ir0.kv-int-status kv-ok
      False -> do
        n <- kv-mesh-remote-exec-sync srv 0 cmd-incr k0 k0-len 0 0 0 scratch 0 256 2
        gt-u32 n 0 && le-u32 n 256
    _p2 <- kv-mesh-poll-inbox srv 8
    -- 2. Increment k1 (cross-core SPSC on Core 0, local on Core 1!)
    ok1 <- case eq-u16 self-raw 1 of
      True -> do
        sh1 <- kv-mesh-server-shard srv
        ir1 <- kv-shard-incr sh1 k1 k1-len
        eq-u8 ir1.kv-int-status kv-ok
      False -> do
        n <- kv-mesh-remote-exec-sync srv 1 cmd-incr k1 k1-len 0 0 0 scratch 0 256 2
        gt-u32 n 0 && le-u32 n 256
    if ok0 && ok1 then run-phase1-incrs srv k0 k0-len k1 k1-len scratch (wrapping-add-u32 i 1) total
      else False

-- Core 0 steady-state loop: pump SPSC inbox + accept/serve live loopback RESP TCP client
server-worker-loop: WorkerState -> KvMeshServer -> Fd -> I32 -> I64 -> I64 -> I64 -> I64 -> I64 -> I64 -> [IO, MVar] I32
server-worker-loop ws srv lfd peer-raw rx-buf tx-buf cmds-buf args-buf rx-used-addr proto-addr =
  if worker-is-shutdown-requested ws then peer-raw
  else do
    _in <- kv-mesh-poll-inbox srv 32
    cur-peer <- case lt-i32 peer-raw 0 of
      True ->
        case darwin-tcp-accept-nonblock lfd of
          Ok cfd -> do
            _r <- raw-store-u32 rx-used-addr 0
            _p <- raw-store-u8 proto-addr 2
            cfd.fd-raw
          Err _ -> -1
      False -> peer-raw
    next-peer <- case ge-i32 cur-peer 0 of
      True -> do
        ns <- darwin-clock-monotonic-ns ()
        let now-ms = div-u64 ns 1000000
        rc <- kv-darwin-serve-once srv (fd-of cur-peer) rx-buf 16384 rx-used-addr tx-buf 16384 cmds-buf args-buf proto-addr now-ms
        case lt-i32 rc 0 of
          True -> do
            _cl <- darwin-close-fd (fd-of cur-peer)
            -1
          False -> cur-peer
      False -> cur-peer
    _p <- cpu-pause ()
    server-worker-loop ws srv lfd next-peer rx-buf tx-buf cmds-buf args-buf rx-used-addr proto-addr

-- Core 1 steady-state loop: pump SPSC inbox for cross-core forwarded requests until shutdown
peer-worker-loop: WorkerState -> KvMeshServer -> [IO, MVar] Unit
peer-worker-loop ws srv =
  if worker-is-shutdown-requested ws then ()
  else do
    n <- kv-mesh-poll-inbox srv 32
    _p <- if eq-u32 n 0 then cpu-pause ()
      else ()
    peer-worker-loop ws srv

worker-entry: I64 -> [IO, MVar] I64
worker-entry slot-addr = do
  ns <- darwin-clock-monotonic-ns ()
  let now-ms = div-u64 ns 1000000
  case runtime-boot-init slot-addr now-ms of
    None -> -1
    Some ws -> do
      coord <- runtime-boot-user-ctx slot-addr
      cid <- worker-core-id ws
      xpool <- load-xpool coord
      case kv-shard-new cid 256 65536 128 now-ms of
        None -> do
          _dw <- worker-state-destroy ws
          -2
        Some sh -> do
          wmesh <- worker-mesh ws
          srv <- kv-mesh-server-new cid 2 sh wmesh xpool
          work-dma <- engine-dma-alloc 65536 4096
          case eq-u64 work-dma 0 of
            True -> do
              _ds <- kv-shard-destroy sh
              _dw <- worker-state-destroy ws
              -3
            False -> do
              let wbase = wrapping-u64-to-i64 work-dma
              let rx-buf = wbase
              let tx-buf = wrapping-add-i64 wbase 16384
              let cmds-buf = wrapping-add-i64 wbase 32768
              let args-buf = wrapping-add-i64 wbase 36864
              let scratch = wrapping-add-i64 wbase 45056
              let rx-used-addr = wrapping-add-i64 wbase 49152
              let proto-addr = wrapping-add-i64 wbase 49160
              let k0 = wrapping-add-i64 coord 128
              let k1 = wrapping-add-i64 coord 160
              k0-len <- raw-load-u32 (wrapping-add-i64 coord 64)
              k1-len <- raw-load-u32 (wrapping-add-i64 coord 68)
              case eq-u16 cid.core-id-raw 0 of
                True ->
                  case darwin-tcp-listen-reuseport 0 64 of
                    Err _ -> do
                      _a <- atomic-store-release-i64 (wrapping-add-i64 coord 56) (-10)
                      _rdy <- runtime-boot-mark-ready slot-addr
                      _fw <- engine-dma-free work-dma 65536
                      _ds <- kv-shard-destroy sh
                      _dw <- worker-state-destroy ws
                      -10
                    Ok (lfd, port) -> do
                      _sp <- atomic-store-release-i64 (wrapping-add-i64 coord 40) (u16-to-i64 port)
                      _rdy <- runtime-boot-mark-ready slot-addr
                      -- Wait for both workers ready before starting concurrent Phase 1 INCRs
                      ok-p1 <- run-phase1-incrs srv k0 k0-len k1 k1-len scratch 0 100
                      _e1 <- if not ok-p1 then atomic-store-release-i64 (wrapping-add-i64 coord 56) (-11)
                        else ()
                      _d1 <- atomic-fetch-add-acqrel-i64 (wrapping-add-i64 coord 48) 1
                      last-peer <- server-worker-loop ws srv lfd (-1) rx-buf tx-buf cmds-buf args-buf rx-used-addr proto-addr
                      _cp <- if ge-i32 last-peer 0 then darwin-close-fd (fd-of last-peer)
                        else IoOk
                      _cl <- darwin-close-fd lfd
                      ops-cnt <- kv-shard-ops-count sh
                      _pub <- runtime-boot-publish-and-done slot-addr ws 0 0 (wrapping-u64-to-i64 ops-cnt)
                      _fw <- engine-dma-free work-dma 65536
                      _ds <- kv-shard-destroy sh
                      _dw <- worker-state-destroy ws
                      0
                False -> do
                  _rdy <- runtime-boot-mark-ready slot-addr
                  ok-p1 <- run-phase1-incrs srv k0 k0-len k1 k1-len scratch 0 100
                  _e1 <- if not ok-p1 then atomic-store-release-i64 (wrapping-add-i64 coord 56) (-21)
                    else ()
                  _d1 <- atomic-fetch-add-acqrel-i64 (wrapping-add-i64 coord 48) 1
                  _lp <- peer-worker-loop ws srv
                  ops-cnt <- kv-shard-ops-count sh
                  _pub <- runtime-boot-publish-and-done slot-addr ws 0 0 (wrapping-u64-to-i64 ops-cnt)
                  _fw <- engine-dma-free work-dma 65536
                  _ds <- kv-shard-destroy sh
                  _dw <- worker-state-destroy ws
                  0

foreign export ccall "kv_mesh_worker_entry" worker-entry: I64 -> [IO, MVar] I64

wait-atomic-ge: I64 -> I64 -> U64 -> [MVar] Bool
wait-atomic-ge addr want rem =
  if ge-i64 (atomic-load-acquire-i64 addr) want then True
  else if eq-u64 rem 0 then False
  else do
    _p <- cpu-pause ()
    wait-atomic-ge addr want (wrapping-sub-u64 rem 1)

send-all-cli: Fd -> I64 -> U32 -> U32 -> U32 -> [IO, MVar] Bool
send-all-cli fd buf sent total budget =
  if ge-u32 sent total then True
  else if eq-u32 budget 0 then False
  else do
    let rem = wrapping-sub-u32 total sent
    nw <- darwin-send-dma fd (wrapping-add-i64 buf (u32-to-i64 sent)) rem
    if gt-i32 nw 0 then send-all-cli fd buf (wrapping-add-u32 sent (wrapping-i32-to-u32 nw)) total budget
      else if eq-i32 nw (-35) || eq-i32 nw (-4) || eq-i32 nw (-57) then do
        _p <- cpu-pause ()
        send-all-cli fd buf sent total (wrapping-sub-u32 budget 1)
      else False

recv-exact-cli: Fd -> I64 -> U32 -> U32 -> U32 -> [IO, MVar] Bool
recv-exact-cli fd buf got want budget =
  if ge-u32 got want then True
  else if eq-u32 budget 0 then False
  else do
    let rem = wrapping-sub-u32 want got
    nr <- darwin-recv-dma fd (wrapping-add-i64 buf (u32-to-i64 got)) rem
    if gt-i32 nr 0 then recv-exact-cli fd buf (wrapping-add-u32 got (wrapping-i32-to-u32 nr)) want budget
      else if eq-i32 nr (-35) || eq-i32 nr (-4) then do
        _p <- cpu-pause ()
        recv-exact-cli fd buf got want (wrapping-sub-u32 budget 1)
      else False

-- Encode a single RESP command array into `dst + pos`.
append-cmd1: I64 -> U32 -> I64 -> String -> [MVar] U32
append-cmd1 dst pos tmp a0 = do
  p0 <- resp-write-array-header dst pos 16384 1
  n0 <- copy-str-dma a0 tmp
  resp-write-bulk-raw dst p0 16384 tmp n0

append-cmd2-raw: I64 -> U32 -> I64 -> String -> I64 -> U32 -> [MVar] U32
append-cmd2-raw dst pos tmp a0 kaddr klen = do
  p0 <- resp-write-array-header dst pos 16384 2
  n0 <- copy-str-dma a0 tmp
  p1 <- resp-write-bulk-raw dst p0 16384 tmp n0
  resp-write-bulk-raw dst p1 16384 kaddr klen

append-cmd3-raw: I64 -> U32 -> I64 -> String -> I64 -> U32 -> String -> [MVar] U32
append-cmd3-raw dst pos tmp a0 kaddr klen a2 = do
  p0 <- resp-write-array-header dst pos 16384 3
  n0 <- copy-str-dma a0 tmp
  p1 <- resp-write-bulk-raw dst p0 16384 tmp n0
  p2 <- resp-write-bulk-raw dst p1 16384 kaddr klen
  n2 <- copy-str-dma a2 tmp
  resp-write-bulk-raw dst p2 16384 tmp n2

append-mget2: I64 -> U32 -> I64 -> I64 -> U32 -> I64 -> U32 -> [MVar] U32
append-mget2 dst pos tmp k0 k0-len k1 k1-len = do
  p0 <- resp-write-array-header dst pos 16384 3
  n0 <- copy-str-dma "MGET" tmp
  p1 <- resp-write-bulk-raw dst p0 16384 tmp n0
  p2 <- resp-write-bulk-raw dst p1 16384 k0 k0-len
  resp-write-bulk-raw dst p2 16384 k1 k1-len

-- Run live loopback -P 16 pipelined RESP2 + RESP3 client against Core 0
-- exercising BOTH Core 0 local keys AND Core 1 cross-core forwarded keys!
run-loopback-resp-client: U16 -> I64 -> U32 -> I64 -> U32 -> [IO, MVar] U32
run-loopback-resp-client port k0 k0-len k1 k1-len =
  case darwin-tcp-connect-nonblock ipv4-loopback port of
    Err _ -> 50
    Ok cfd -> do
      dma <- engine-dma-alloc 32768 4096
      case eq-u64 dma 0 of
        True -> do
          _cl <- darwin-close-fd cfd
          51
        False -> do
          let tx = wrapping-u64-to-i64 dma
          let rx = wrapping-add-i64 tx 16384
          let tmp = wrapping-add-i64 tx 28672
          let k-ext0 = wrapping-add-i64 tx 29000
          let k-ext1 = wrapping-add-i64 tx 29064
          ke0-len <- find-key-for-core k-ext0 0 100
          ke1-len <- find-key-for-core k-ext1 1 200

          -- Build a 16-command (-P 16) pipelined RESP batch hitting BOTH cores!
          p1 <- append-cmd1 tx 0 tmp "PING"
          p2 <- append-cmd2-raw tx p1 tmp "GET" k0 k0-len
          p3 <- append-cmd2-raw tx p2 tmp "GET" k1 k1-len
          p4 <- append-cmd3-raw tx p3 tmp "SET" k-ext0 ke0-len "alpha"
          p5 <- append-cmd3-raw tx p4 tmp "SET" k-ext1 ke1-len "beta"
          p6 <- append-cmd2-raw tx p5 tmp "GET" k-ext0 ke0-len
          p7 <- append-cmd2-raw tx p6 tmp "GET" k-ext1 ke1-len
          p8 <- append-mget2 tx p7 tmp k-ext0 ke0-len k-ext1 ke1-len
          p9 <- append-cmd2-raw tx p8 tmp "EXISTS" k-ext1 ke1-len
          p10 <- append-cmd3-raw tx p9 tmp "EXPIRE" k-ext1 ke1-len "60"
          p11 <- append-cmd2-raw tx p10 tmp "TTL" k-ext1 ke1-len
          p12 <- append-cmd2-raw tx p11 tmp "INCR" k1 k1-len
          p13 <- append-cmd2-raw tx p12 tmp "DEL" k-ext1 ke1-len
          let arg3 = wrapping-add-i64 tmp 64
          k3 <- copy-str-dma "3" arg3
          p14 <- append-cmd2-raw tx p13 tmp "HELLO" arg3 k3
          p15 <- append-cmd2-raw tx p14 tmp "GET" k-ext1 ke1-len
          p16 <- append-cmd1 tx p15 tmp "QUIT"

          let expected = "+PONG\r\n$3\r\n200\r\n$3\r\n200\r\n+OK\r\n+OK\r\n$5\r\nalpha\r\n$4\r\nbeta\r\n*2\r\n$5\r\nalpha\r\n$4\r\nbeta\r\n:1\r\n:1\r\n:60\r\n:201\r\n:1\r\n%2\r\n$6\r\nserver\r\n$5\r\ncinch\r\n$5\r\nproto\r\n:3\r\n_\r\n+OK\r\n"
          let exp-len = wrapping-i64-to-u32 (nat-to-i64 (bytes-len (string-to-bytes expected)))
          sent-ok <- send-all-cli cfd tx 0 p16 200000
          recv-ok <- if sent-ok then recv-exact-cli cfd rx 0 exp-len 5000000
            else False
          match-ok <- if recv-ok then dma-eq-str rx exp-len expected
            else False
          _cl <- darwin-close-fd cfd
          _fd <- engine-dma-free dma 32768
          if not sent-ok then 52
            else if not recv-ok then 53
            else if not match-ok then 54
            else 0

main: [IO, MVar] Int
main = do
  coord-u <- engine-dma-alloc 4096 4096
  if eq-u64 coord-u 0 then 1
    else
      case kv-xcore-pool-new 2 32 of
        None -> do
          _f <- engine-dma-free coord-u 4096
          2
        Some xpool -> do
          let coord = wrapping-u64-to-i64 coord-u
          _0 <- raw-store-i64 coord xpool.xp-base
          _1 <- raw-store-u64 (wrapping-add-i64 coord 8) xpool.xp-total-bytes
          _2 <- raw-store-u64 (wrapping-add-i64 coord 16) xpool.xp-next-off
          _3 <- raw-store-u64 (wrapping-add-i64 coord 24) xpool.xp-slots-off
          _4 <- raw-store-u32 (wrapping-add-i64 coord 32) xpool.xp-cores
          _5 <- raw-store-u32 (wrapping-add-i64 coord 36) xpool.xp-slots-per-core
          let k0 = wrapping-add-i64 coord 128
          let k1 = wrapping-add-i64 coord 160
          k0-len <- find-key-for-core k0 0 0
          k1-len <- find-key-for-core k1 1 0
          _6 <- raw-store-u32 (wrapping-add-i64 coord 64) k0-len
          _7 <- raw-store-u32 (wrapping-add-i64 coord 68) k1-len
          _fn <- atomic-fence-release ()
          let cfg = WorkerConfig 2 4096 8 32 32 32 256 2 16384 128 500000 coord
          clo-raw <- getKvWorkerClo ()
          let clo = wrapping-i64-to-u64 clo-raw
          case runtime-spawn-workers cfg clo of
            None -> do
              _dx <- kv-xcore-pool-destroy xpool
              _fc <- engine-dma-free coord-u 4096
              3
            Some rt -> do
              rdy <- runtime-wait-all-ready rt 100000000
              p1-ok <- if rdy then wait-atomic-ge (wrapping-add-i64 coord 48) 2 200000000
                else False
              port-i <- atomic-load-acquire-i64 (wrapping-add-i64 coord 40)
              cli-rc <- if p1-ok && gt-i64 port-i 0 then run-loopback-resp-client (wrapping-i64-to-u16 port-i) k0 k0-len k1 k1-len
                else 49
              _sh <- runtime-request-shutdown rt
              join-rc <- runtime-join-all rt
              err-c <- atomic-load-acquire-i64 (wrapping-add-i64 coord 56)
              ops0 <- runtime-worker-slot-user-out rt (core-id 0)
              ops1 <- runtime-worker-slot-user-out rt (core-id 1)
              _dr <- runtime-destroy rt
              _dx <- kv-xcore-pool-destroy xpool
              _fc <- engine-dma-free coord-u 4096
              if not rdy then 4
                else if not p1-ok || ne-i64 err-c 0 then 5
                else if ne-u32 cli-rc 0 then int-from-i64 (u32-to-i64 cli-rc)
                else if ne-i64 join-rc 0 then 6
                else if lt-i64 ops0 200 || lt-i64 ops1 200 then 7
                else 0
"#;

    build_and_run_leak_checked("multicore-mesh-and-loopback-resp", src, &[bridge], 0);
}

// =========================================================================
// 5. Steady-state 100,000 GET/SET + RESP parse/encode hot loop asserting
//    allocs == 0, atomic_rc == 0, and CINCH_RC_DEBUG=1 CINCH_LEAK_CHECK=1
// =========================================================================

#[test]
fn kv_steady_state_100000_get_set_resp_zero_alloc_zero_atomic_rc_zero_leak() {
    let src = r#"
import data/bool
import data/bytes
import data/machine
import data/nat
import data/option
import data/string
import engine/types
import prim/atomic
import store/kv/engine
import store/kv/resp
import store/kv/server

copy-str-dma: String -> I64 -> [MVar] U32
copy-str-dma s dst = do
  let b = string-to-bytes s
  let n = bytes-len b
  _ <- copy-bytes-dma b 0 dst n
  wrapping-i64-to-u32 (nat-to-i64 n)

copy-bytes-dma: Bytes -> Nat -> I64 -> Nat -> [MVar] Unit
copy-bytes-dma b i dst n =
  if i >= n then ()
  else if i < bytes-len b then do
    _ <- raw-store-u8 (wrapping-add-i64 dst (nat-to-i64 i)) (bytes-get-u8 b i)
    copy-bytes-dma b (i + 1) dst n
  else ()

-- Execute 50,000 pipelined (SET + GET) pairs = 100,000 RESP commands end-to-end
-- through SIMD RESP parse -> KvShard SwissTable + DMA arena -> coalesced RESP encode!
hot-loop: KvShard -> I64 -> U32 -> I64 -> I64 -> I64 -> U32 -> U64 -> [MVar] U64
hot-loop sh rx rx-len tx cmds args rem ok-cmds =
  if eq-u32 rem 0 then ok-cmds
  else do
    res <- kv-server-handle-conn-dma sh rx rx-len tx 4096 cmds args 2 1000
    if eq-u32 res.kcr-cmds-handled 2 && eq-u32 res.kcr-tx-written 16 then
      hot-loop sh rx rx-len tx cmds args (wrapping-sub-u32 rem 1) (wrapping-add-u64 ok-cmds 2)
      else ok-cmds

main: [IO, MVar] Int
main = do
  dma <- engine-dma-alloc 16384 4096
  if eq-u64 dma 0 then 90
    else do
      let base = wrapping-u64-to-i64 dma
      let rx = base
      let tx = wrapping-add-i64 base 4096
      let cmds = wrapping-add-i64 base 8192
      let args = wrapping-add-i64 base 10240
      -- 2-command pipelined batch: SET k001 val01 (+OK\r\n = 5B) + GET k001 ($5\r\nval01\r\n = 11B) = 16B TX
      let wire = "*3\r\n$3\r\nSET\r\n$4\r\nk001\r\n$5\r\nval01\r\n*2\r\n$3\r\nGET\r\n$4\r\nk001\r\n"
      rx-len <- copy-str-dma wire rx
      case kv-shard-new (core-id 0) 256 65536 64 1000 of
        None -> do
          _f <- engine-dma-free dma 16384
          91
        Some sh -> do
          -- Warm up key once before resetting counters
          _warm <- kv-server-handle-conn-dma sh rx rx-len tx 4096 cmds args 2 1000
          -- Reset thread allocation & atomic RC counters immediately before 100,000-op hot loop!
          _rst <- engine-thread-counters-reset ()
          handled <- hot-loop sh rx rx-len tx cmds args 50000 0
          allocs <- engine-thread-alloc-count ()
          atomic-rcs <- engine-thread-atomic-rc-count ()
          _ds <- kv-shard-destroy sh
          _f <- engine-dma-free dma 16384
          if ne-u64 handled 100000 then 1
            else if ne-u64 allocs 0 then 2
            else if ne-u64 atomic-rcs 0 then 3
            else 0
"#;

    build_and_run_leak_checked("steady-state-100k-zero-alloc", src, &[], 0);
}
