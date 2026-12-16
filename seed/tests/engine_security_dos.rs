//! Comprehensive integration, POD ABI layout, `#[no-alloc]` audit, adversarial
//! L4/L7 DoS simulation suite, live unified `Net.Http.Server` DoS defense test,
//! and 100,000-cycle zero-allocation / zero-atomic-RC / leak-checked benchmark
//! for `Engine.Security.Dos` (Wave 7C `w7c-dos-shield`).
//!
//! Routed through `common::drive_with_profile_opts` / `common::check_interfaces`
//! so the exact same suite runs against both the Rust seed and Stage 3.

mod common;

use cinch::check::StageMode;
use cinch::core::TargetProfile;
use cinch::driver::{DriverOptions, Mode, Package};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const STDLIB_PKG: &str = include_str!("../../packages/stdlib/package.toml");

fn fresh_dir(tag: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "cinch-engine-security-dos-{tag}-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn build_and_run_leak_checked(tag: &str, src: &str, expected_code: i32) -> (String, String) {
    let dir = fresh_dir(tag);
    std::fs::write(dir.join("Main.cinch"), src).expect("write Main.cinch");
    let exe = dir.join(format!("dos-{tag}"));
    let opts = DriverOptions::default();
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
        .env("CINCH_HEAP_LIMIT", "128M")
        .output()
        .expect("run built binary");
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(
        out.status.code(),
        Some(expected_code),
        "{tag}: expected exit {expected_code}, got {:?}\nstdout:\n{stdout}\nstderr:\n{stderr}",
        out.status.code()
    );
    assert!(
        stderr.contains("cinch-leak: live=0 immortal=0 leaked=0"),
        "{tag}: expected clean leak check (`leaked=0`), got stderr:\n{stderr}"
    );
    (stdout, stderr)
}

// =========================================================================
// 1. Manifest Registration, POD ABI Layouts (`DosPolicy`, `ConnDosState`,
//    `DosTelemetry`), and Compile-Time `#[no-alloc]` Hot-Path Interface Audit
// =========================================================================

#[test]
fn engine_security_dos_manifest_pod_layouts_and_no_alloc_audit() {
    let pkg = Package::parse(STDLIB_PKG).expect("parse packages/stdlib/package.toml");
    let entry = pkg
        .modules
        .iter()
        .find(|m| m.name == "Engine.Security.Dos")
        .expect("Engine.Security.Dos missing from packages/stdlib/package.toml modules");
    assert_eq!(entry.path, "Engine/Security/Dos.cinch");

    // Compile-time #[no-alloc] audit across EVERY hot-path guard function & builder
    let dir = fresh_dir("no-alloc-audit");
    std::fs::write(
        dir.join("Main.cinch"),
        r#"
import data/bool
import data/machine
import engine/security/dos
import engine/types

#[no-alloc]
audit-dos-all-hot: DosGuard -> I64 -> I64 -> U64 -> [MVar] U32
audit-dos-all-hot g cds tx now-ns = do
  let p0 = dos-policy-default ()
  let p1 = dos-policy-strict ()
  let p2 = dos-policy-permissive ()
  let p3 = (dos-with-header-timeout 5000000000 1000000000
    (dos-with-min-header-rate 512 8192 32 4096
      (dos-with-body-timeout 10000000000 2097152
        (dos-with-min-body-rate 2048
          (dos-with-write-timeout 5000000000 2000000000
            (dos-with-min-write-rate 2048
              (dos-with-idle-timeout 30000000000 500
                (dos-with-max-conns 4096 64
                  (dos-with-per-ip-limits 64 50 100 500 1000
                    (dos-with-h2-budgets 20 40 8 100 4 64 16384
                      (dos-with-h3-quic-limits 30 256
                        (dos-with-ws-limits 32768 524288 32
                          (dos-with-overload-shed 85
                            (dos-with-hash-seed 12345 67890 p0))))))))))))))
  _ <- dos-guard-set-policy g p3
  _ <- dos-guard-policy g
  let ip4 = dos-ip-v4 0x0A000001
  let ip6 = dos-ip-v6-slash64 0x20010DB800000001
  let kh = dos-keyed-hash-u64 p1.pol-hash-seed-lo p2.pol-hash-seed-hi ip6.ip-hi ip6.ip-lo
  let _bi = dos-ip-bucket-index p3 ip4 1023
  _ <- conn-dos-init-dma cds p3 ip4 now-ns
  v0 <- dos-on-accept g ip4 now-ns
  v1 <- dos-on-header-bytes g cds 64 4 24 now-ns
  v2 <- dos-check-tick g cds now-ns
  v3 <- dos-on-request-start g cds now-ns
  v4 <- dos-on-body-bytes g cds 256 now-ns
  v5 <- dos-on-write-progress g cds 512 now-ns
  v6 <- dos-on-zero-window g cds now-ns
  v7 <- dos-on-h2-reset g cds now-ns
  v8 <- dos-on-h2-ctrl g cds now-ns
  v9 <- dos-on-h2-continuation g cds (eq-u32 0 0)
  v10 <- dos-on-h2-empty-frame g cds (eq-u32 0 1)
  v11 <- dos-on-decompressed-headers g cds 128 (eq-u32 0 0)
  v12 <- dos-check-h2-concurrent-streams g 8
  v13 <- dos-on-quic-initial g ip6 now-ns (eq-u32 0 1)
  _ <- dos-should-require-quic-retry g
  _ <- dos-on-quic-handshake-done g
  v14 <- dos-on-ws-fragment g cds 64 (eq-u32 0 0)
  _ <- dos-on-close g ip4
  w <- dos-write-rejection-http1-dma (dos-reject429 ()) tx 0 256
  tel <- dos-telemetry-snapshot g
  let sum0 = wrapping-add-u32 (u8-to-u32 v0.dos-verdict-code) (u8-to-u32 v1.dos-verdict-code)
  let sum1 = wrapping-add-u32 (u8-to-u32 v2.dos-verdict-code) (u8-to-u32 v3.dos-verdict-code)
  let sum2 = wrapping-add-u32 (u8-to-u32 v4.dos-verdict-code) (u8-to-u32 v5.dos-verdict-code)
  let sum3 = wrapping-add-u32 (u8-to-u32 v6.dos-verdict-code) (u8-to-u32 v7.dos-verdict-code)
  let sum4 = wrapping-add-u32 (u8-to-u32 v8.dos-verdict-code) (u8-to-u32 v9.dos-verdict-code)
  let sum5 = wrapping-add-u32 (u8-to-u32 v10.dos-verdict-code) (u8-to-u32 v11.dos-verdict-code)
  let sum6 = wrapping-add-u32 (u8-to-u32 v12.dos-verdict-code) (u8-to-u32 v13.dos-verdict-code)
  let sum7 = wrapping-add-u32 (u8-to-u32 v14.dos-verdict-code) (wrapping-add-u32 w (wrapping-u64-to-u32 (wrapping-add-u64 kh tel.tel-slowloris)))
  wrapping-add-u32 (wrapping-add-u32 (wrapping-add-u32 sum0 sum1) (wrapping-add-u32 sum2 sum3))
    (wrapping-add-u32 (wrapping-add-u32 sum4 sum5) (wrapping-add-u32 sum6 sum7))

main: Int
main = 0
"#,
    )
    .expect("write Main.cinch");

    let ifaces = common::check_interfaces(&dir, "Main.cinch")
        .expect("Engine.Security.Dos #[no-alloc] audit must check cleanly");
    let main_iface = ifaces
        .iter()
        .find(|i| i.module == "Main")
        .expect("Main interface present");
    let entry = main_iface
        .assertions
        .iter()
        .find(|a| a.name == "audit-dos-all-hot")
        .expect("missing assertion for audit-dos-all-hot");
    assert!(
        entry.facts.iter().any(|f| f == "no-alloc"),
        "expected no-alloc fact on audit-dos-all-hot, got {:?}",
        entry.facts
    );
    let _ = std::fs::remove_dir_all(&dir);

    // Runtime POD layout + preset & DMA round-trip verification
    let pod_src = r#"
import data/bool
import data/machine
import data/option
import engine/security/dos
import engine/types

main: [IO, MVar] Int
main =
  let pd = dos-policy-default () in
  let ps = dos-policy-strict () in
  let pp = dos-policy-permissive () in
  -- Verify exact documented default & strict thresholds
  let ok-def = (eq-u64 pd.pol-header-timeout-ns 10000000000
    && eq-u64 pd.pol-header-grace-ns 2000000000
    && eq-u32 pd.pol-min-header-rate-bps 256
    && eq-u32 pd.pol-max-header-bytes 16384
    && eq-u32 pd.pol-max-header-count 64
    && eq-u32 pd.pol-max-request-line-bytes 8192
    && eq-u64 pd.pol-body-timeout-ns 30000000000
    && eq-u32 pd.pol-min-body-rate-bps 1024
    && eq-u64 pd.pol-max-body-bytes 10485760
    && eq-u64 pd.pol-write-timeout-ns 15000000000
    && eq-u32 pd.pol-min-write-rate-bps 1024
    && eq-u64 pd.pol-max-zero-window-ns 5000000000
    && eq-u64 pd.pol-idle-keepalive-timeout-ns 60000000000
    && eq-u32 pd.pol-max-requests-per-conn 10000
    && eq-u32 pd.pol-max-conns-per-core 8192
    && eq-u32 pd.pol-max-conns-per-ip 256
    && eq-u32 pd.pol-per-ip-conn-rate-per-sec 100
    && eq-u32 pd.pol-per-ip-conn-burst 200
    && eq-u32 pd.pol-per-ip-req-rate-per-sec 1000
    && eq-u32 pd.pol-per-ip-req-burst 2000
    && eq-u32 pd.pol-h2-max-resets-per-sec 50
    && eq-u32 pd.pol-h2-reset-burst 100
    && eq-u32 pd.pol-h2-max-continuations 16
    && eq-u32 pd.pol-h2-max-ctrl-frames-per-sec 200
    && eq-u32 pd.pol-h2-max-empty-frames 8
    && eq-u32 pd.pol-h2-max-concurrent-streams 128
    && eq-u32 pd.pol-max-decompressed-header-bytes 32768
    && eq-u32 pd.pol-quic-retry-threshold-pct 50
    && eq-u32 pd.pol-quic-max-handshakes-in-flight 512
    && eq-u32 pd.pol-ws-max-frame-bytes 65536
    && eq-u32 pd.pol-ws-max-message-bytes 1048576
    && eq-u32 pd.pol-ws-max-fragments 64
    && eq-u32 pd.pol-shed-load-threshold-pct 90) in
  let ok-strict = (eq-u64 ps.pol-header-timeout-ns 3000000000
    && eq-u64 ps.pol-header-grace-ns 1000000000
    && eq-u32 ps.pol-min-header-rate-bps 1024
    && eq-u32 ps.pol-max-header-bytes 8192
    && eq-u32 ps.pol-max-header-count 32
    && eq-u32 ps.pol-max-request-line-bytes 4096
    && eq-u64 ps.pol-body-timeout-ns 10000000000
    && eq-u32 ps.pol-min-body-rate-bps 4096
    && eq-u64 ps.pol-max-body-bytes 1048576
    && eq-u64 ps.pol-write-timeout-ns 5000000000
    && eq-u32 ps.pol-min-write-rate-bps 4096
    && eq-u64 ps.pol-max-zero-window-ns 2000000000
    && eq-u64 ps.pol-idle-keepalive-timeout-ns 15000000000
    && eq-u32 ps.pol-max-requests-per-conn 1000
    && eq-u32 ps.pol-max-conns-per-core 2048
    && eq-u32 ps.pol-max-conns-per-ip 32
    && eq-u32 ps.pol-per-ip-conn-rate-per-sec 20
    && eq-u32 ps.pol-per-ip-conn-burst 40
    && eq-u32 ps.pol-per-ip-req-rate-per-sec 100
    && eq-u32 ps.pol-per-ip-req-burst 200
    && eq-u32 ps.pol-h2-max-resets-per-sec 10
    && eq-u32 ps.pol-h2-reset-burst 20
    && eq-u32 ps.pol-h2-max-continuations 6
    && eq-u32 ps.pol-h2-max-ctrl-frames-per-sec 60
    && eq-u32 ps.pol-h2-max-empty-frames 3
    && eq-u32 ps.pol-h2-max-concurrent-streams 64
    && eq-u32 ps.pol-max-decompressed-header-bytes 16384
    && eq-u32 ps.pol-quic-retry-threshold-pct 20
    && eq-u32 ps.pol-quic-max-handshakes-in-flight 128
    && eq-u32 ps.pol-ws-max-frame-bytes 16384
    && eq-u32 ps.pol-ws-max-message-bytes 262144
    && eq-u32 ps.pol-ws-max-fragments 16
    && eq-u32 ps.pol-shed-load-threshold-pct 80) in
  let ok-perm = (gt-u64 pp.pol-header-timeout-ns pd.pol-header-timeout-ns
    && gt-u32 pp.pol-max-conns-per-core pd.pol-max-conns-per-core) in
  -- Verify ConnDosState exact 96B stride & DMA round-trip
  do
    slab <- engine-dma-alloc 4096 4096
    let cds-addr = wrapping-u64-to-i64 slab
    let ip = dos-ip-v4 0xC0A8010A
    _ <- conn-dos-init-dma cds-addr ps ip 999000000
    loaded <- conn-dos-load-dma cds-addr
    let ok-cds = (eq-u32 conn-dos-state-stride 96
      && eq-u64 loaded.cds-ip-hi ip.ip-hi
      && eq-u64 loaded.cds-ip-lo ip.ip-lo
      && eq-u64 loaded.cds-phase-start-ns 999000000
      && eq-u32 loaded.cds-reset-tokens 20
      && eq-u32 loaded.cds-ctrl-tokens 60
      && eq-u8 loaded.cds-phase phase-reading-head
      && eq-u8 loaded.cds-active 1)
    -- Verify DosGuard policy DMA round-trip
    case dos-guard-new ps 256 of
      None -> do
        _ <- engine-dma-free slab 4096
        10
      Some g -> do
        got-pol <- dos-guard-policy g
        tel <- dos-telemetry-snapshot g
        tc <- dos-guard-table-cap g
        let ok-guard = (dos-guard-valid g
          && eq-u32 tc 256
          && eq-u64 got-pol.pol-header-timeout-ns 3000000000
          && eq-u32 got-pol.pol-shed-load-threshold-pct 80
          && eq-u64 tel.tel-slowloris 0
          && eq-u64 tel.tel-ip-evictions 0)
        _ <- dos-guard-destroy g
        _ <- engine-dma-free slab 4096
        if not ok-def then 1
          else if not ok-strict then 2
          else if not ok-perm then 3
          else if not ok-cds then 4
          else if not ok-guard then 5
          else 0
"#;
    build_and_run_leak_checked("pod-layouts", pod_src, 0);
}

// =========================================================================
// 2. Complete Adversarial DoS Attack Simulation Suite (Virtual Clock)
//    Slowloris, Slow POST / RUDY, Slow Read / CVE-2019-9511, Idle Keep-Alive,
//    Max Requests/Conn, Per-IP Cap + GCRA Rate Flood + IPv6 /64 + 10,000
//    Spoofed IPs, HTTP/2 Rapid Reset / Ctrl / CONTINUATION / Empty / Bomb,
//    QUIC Initial Flood -> Auto Stateless Retry, WS Fragment Bomb, Adaptive
//    90% Overload Shedding, Rejection Wire Format, & HashDoS Seed Divergence
// =========================================================================

#[test]
fn engine_security_dos_adversarial_attack_simulation_suite() {
    let src = r#"
import data/bool
import data/bytes
import data/core
import data/machine
import data/nat
import data/option
import data/string
import engine/security/dos
import engine/sim
import engine/sim/faults
import engine/types
import prim/atomic

dma-contains-at: I64 -> U32 -> Bytes -> Nat -> Nat -> [MVar] Bool
dma-contains-at hay pos needle i n =
  if i >= n then True
  else if i < bytes-len needle then do
    hb <- raw-load-u8 (wrapping-add-i64 hay (u32-to-i64 (wrapping-add-u32 pos (wrapping-i64-to-u32 (nat-to-i64 i)))))
    if ne-u8 hb (bytes-get-u8 needle i) then False
      else dma-contains-at hay pos needle (i + 1) n
  else False

dma-contains-loop: I64 -> U32 -> U32 -> Bytes -> Nat -> [MVar] Bool
dma-contains-loop hay pos limit needle n =
  if gt-u32 pos limit then False
  else if dma-contains-at hay pos needle 0 n then True
  else dma-contains-loop hay (wrapping-add-u32 pos 1) limit needle n

dma-contains-str: I64 -> U32 -> String -> [MVar] Bool
dma-contains-str hay hlen s =
  let nb = string-to-bytes s in
  let n = bytes-len nb in
  let n32 = wrapping-i64-to-u32 (bytes-len-i64 nb) in
  if eq-u32 n32 0 then True
  else if lt-u32 hlen n32 then False
  else dma-contains-loop hay 0 (wrapping-sub-u32 hlen n32) nb n

-- Helper: accept `n` connections from `ip` at `now-ns`, returning number allowed.
accept-n-same-ip: DosGuard -> IpKey -> U64 -> U32 -> U32 -> [MVar] U32
accept-n-same-ip g ip now-ns rem acc =
  if eq-u32 rem 0 then acc
  else do
    v <- dos-on-accept g ip now-ns
    let next-acc = if dos-verdict-is-allow v then wrapping-add-u32 acc 1 else acc
    accept-n-same-ip g ip now-ns (wrapping-sub-u32 rem 1) next-acc

-- Helper: accept + close `n` times from `ip` at `now-ns` to test GCRA burst/rate.
accept-close-burst: DosGuard -> IpKey -> U64 -> U32 -> U32 -> [MVar] U32
accept-close-burst g ip now-ns rem acc =
  if eq-u32 rem 0 then acc
  else do
    v <- dos-on-accept g ip now-ns
    case dos-verdict-is-allow v of
      True -> do
        _ <- dos-on-close g ip
        accept-close-burst g ip now-ns (wrapping-sub-u32 rem 1) (wrapping-add-u32 acc 1)
      False ->
        accept-close-burst g ip now-ns (wrapping-sub-u32 rem 1) acc

-- Helper: 10,000 spoofed random IPs hitting a 1024-bucket guard (accept + close).
spoofed-ip-flood: DosGuard -> U32 -> U32 -> U64 -> U32 -> [MVar] U32
spoofed-ip-flood g i total now-ns allowed =
  if ge-u32 i total then allowed
  else do
    let ip = dos-ip-v4 (wrapping-add-u32 0x0B000001 (wrapping-mul-u32 i 2654435761))
    let t = wrapping-add-u64 now-ns (wrapping-mul-u64 (u32-to-u64 i) 1000)
    v <- dos-on-accept g ip t
    case dos-verdict-is-allow v of
      True -> do
        _ <- dos-on-close g ip
        spoofed-ip-flood g (wrapping-add-u32 i 1) total now-ns (wrapping-add-u32 allowed 1)
      False ->
        spoofed-ip-flood g (wrapping-add-u32 i 1) total now-ns allowed

-- Helper: send `n` H2 resets at `now-ns`, returning count allowed.
h2-reset-burst-loop: DosGuard -> I64 -> U64 -> U32 -> U32 -> [MVar] U32
h2-reset-burst-loop g cds now-ns rem acc =
  if eq-u32 rem 0 then acc
  else do
    v <- dos-on-h2-reset g cds now-ns
    let nxt = if dos-verdict-is-allow v then wrapping-add-u32 acc 1 else acc
    h2-reset-burst-loop g cds now-ns (wrapping-sub-u32 rem 1) nxt

-- Helper: send `n` H2 control frames at `now-ns`, returning count allowed.
h2-ctrl-burst-loop: DosGuard -> I64 -> U64 -> U32 -> U32 -> [MVar] U32
h2-ctrl-burst-loop g cds now-ns rem acc =
  if eq-u32 rem 0 then acc
  else do
    v <- dos-on-h2-ctrl g cds now-ns
    let nxt = if dos-verdict-is-allow v then wrapping-add-u32 acc 1 else acc
    h2-ctrl-burst-loop g cds now-ns (wrapping-sub-u32 rem 1) nxt

-- Helper: send `n` QUIC Initials from distinct IPs.
quic-initial-loop: DosGuard -> U32 -> U32 -> U64 -> U32 -> [MVar] U32
quic-initial-loop g i n now-ns allowed =
  if ge-u32 i n then allowed
  else do
    let ip = dos-ip-v4 (wrapping-add-u32 0x0C000001 i)
    v <- dos-on-quic-initial g ip now-ns False
    let nxt = if dos-verdict-is-allow v then wrapping-add-u32 allowed 1 else allowed
    quic-initial-loop g (wrapping-add-u32 i 1) n now-ns nxt

quic-done-loop: DosGuard -> U32 -> [MVar] Unit
quic-done-loop g rem =
  if eq-u32 rem 0 then ()
  else do
    _ <- dos-on-quic-handshake-done g
    quic-done-loop g (wrapping-sub-u32 rem 1)

-- Helper: open `n` connections from distinct IPs for adaptive load shedding test.
open-distinct-ips: DosGuard -> U32 -> U32 -> U64 -> U32 -> [MVar] U32
open-distinct-ips g i n now-ns allowed =
  if ge-u32 i n then allowed
  else do
    let ip = dos-ip-v4 (wrapping-add-u32 0x0D000001 i)
    v <- dos-on-accept g ip now-ns
    let nxt = if dos-verdict-is-allow v then wrapping-add-u32 allowed 1 else allowed
    open-distinct-ips g (wrapping-add-u32 i 1) n now-ns nxt

-- Helper: count how many of 64 IPs land in different buckets under two seeds.
count-seed-divergences: DosPolicy -> DosPolicy -> U32 -> U32 -> U32
count-seed-divergences p1 p2 i acc =
  if ge-u32 i 64 then acc
  else
    let ip = dos-ip-v4 (wrapping-add-u32 0x0E000001 i) in
    let b1 = dos-ip-bucket-index p1 ip 1023 in
    let b2 = dos-ip-bucket-index p2 ip 1023 in
    let nxt = if ne-u32 b1 b2 then wrapping-add-u32 acc 1 else acc in
    count-seed-divergences p1 p2 (wrapping-add-u32 i 1) nxt

-- Helper: WS fragment loop
ws-frag-loop: DosGuard -> I64 -> U32 -> U32 -> U32 -> [MVar] U32
ws-frag-loop g cds frame-sz rem acc =
  if eq-u32 rem 0 then acc
  else do
    v <- dos-on-ws-fragment g cds frame-sz False
    let nxt = if dos-verdict-is-allow v then wrapping-add-u32 acc 1 else acc
    ws-frag-loop g cds frame-sz (wrapping-sub-u32 rem 1) nxt

test-entropy-seed-divergence: forall r. [IO, IO r, Mut r, MVar] Bool
test-entropy-seed-divergence = do
  w1 <- sim-world-new 111111 faults-clean
  w2 <- sim-world-new 222222 faults-clean
  p1 <- with-entropy-ops (sim-entropy-ops w1) (\_ -> dos-seed-from-entropy (dos-policy-default ()))
  p2 <- with-entropy-ops (sim-entropy-ops w2) (\_ -> dos-seed-from-entropy (dos-policy-default ()))
  let diffs = count-seed-divergences p1 p2 0 0
  ne-u64 p1.pol-hash-seed-lo p2.pol-hash-seed-lo && gt-u32 diffs 50

main: forall r. [IO, IO r, Mut r, MVar] Int
main = do
  slab <- engine-dma-alloc 8192 4096
  let cds1 = wrapping-u64-to-i64 slab
  let cds2 = wrapping-add-i64 cds1 128
  let tx-buf = wrapping-add-i64 cds1 4096
  let t0 = (10000000000: U64) -- 10s base virtual clock
  let sec = (1000000000: U64)

  -- =====================================================================
  -- A. SLOWLORIS (default & strict + legitimate fast client + 431 bombs)
  -- =====================================================================
  ok-slowloris <- case dos-guard-new (dos-policy-default ()) 256 of
    None -> False
    Some gd -> do
      let att-ip = dos-ip-v4 0x0A010101
      let good-ip = dos-ip-v4 0x0A010102
      _ <- conn-dos-init-dma cds1 (dos-policy-default ()) att-ip t0
      -- Attacker sends 1 byte at t=0, +1s, +2s (inside 2s grace -> allowed)
      a0 <- dos-on-header-bytes gd cds1 1 0 1 t0
      a1 <- dos-on-header-bytes gd cds1 1 0 2 (wrapping-add-u64 t0 sec)
      a2 <- dos-on-header-bytes gd cds1 1 0 3 (wrapping-add-u64 t0 (wrapping-mul-u64 2 sec))
      -- At t = +2.1s (past 2s grace), only 4 bytes vs 256 B/s -> MUST reject 408!
      a3 <- dos-on-header-bytes gd cds1 1 0 4 (wrapping-add-u64 t0 2100000000)
      -- Legitimate fast client sends 512 bytes in 50ms -> 100% allowed!
      _ <- conn-dos-init-dma cds2 (dos-policy-default ()) good-ip t0
      g0 <- dos-on-header-bytes gd cds2 512 8 32 (wrapping-add-u64 t0 50000000)
      -- Oversized header (> 16 KiB) -> 431!
      g1 <- dos-on-header-bytes gd cds2 17000 10 32 (wrapping-add-u64 t0 60000000)
      -- Strict preset: grace 1s, min 1024 B/s, max header count 32, max req line 4096
      _ <- dos-guard-set-policy gd (dos-policy-strict ())
      _ <- conn-dos-init-dma cds1 (dos-policy-strict ()) att-ip t0
      s0 <- dos-on-header-bytes gd cds1 500 2 20 (wrapping-add-u64 t0 1100000000)
      _ <- conn-dos-init-dma cds2 (dos-policy-strict ()) good-ip t0
      s1 <- dos-on-header-bytes gd cds2 128 33 20 (wrapping-add-u64 t0 10000000)
      _ <- conn-dos-init-dma cds2 (dos-policy-strict ()) good-ip t0
      s2 <- dos-on-header-bytes gd cds2 128 2 4097 (wrapping-add-u64 t0 10000000)
      tel <- dos-telemetry-snapshot gd
      _ <- dos-guard-destroy gd
      dos-verdict-is-allow a0 && dos-verdict-is-allow a1 && dos-verdict-is-allow a2
        && dos-verdict-eq a3 (dos-reject408 ())
        && dos-verdict-is-allow g0
        && dos-verdict-eq g1 (dos-reject431 ())
        && dos-verdict-eq s0 (dos-reject408 ())
        && dos-verdict-eq s1 (dos-reject431 ())
        && dos-verdict-eq s2 (dos-reject431 ())
        && eq-u64 tel.tel-slowloris 2
        && eq-u64 tel.tel-header-bomb 3

  -- =====================================================================
  -- B. SLOW POST / RUDY (min body rate 408 + oversized body 413)
  -- =====================================================================
  ok-slow-post <- case dos-guard-new (dos-policy-strict ()) 256 of
    None -> False
    Some gs -> do
      let ip = dos-ip-v4 0x0A020101
      _ <- conn-dos-init-dma cds1 (dos-policy-strict ()) ip t0
      _ <- dos-conn-enter-reading-body cds1 t0
      -- Trickle 100 bytes at +0.5s (allowed), another 100 bytes at +1.1s (200B < 4096 B/s -> 408!)
      b0 <- dos-on-body-bytes gs cds1 100 (wrapping-add-u64 t0 500000000)
      b1 <- dos-on-body-bytes gs cds1 100 (wrapping-add-u64 t0 1100000000)
      -- Fast body allowed, then > 1 MiB -> 413!
      _ <- conn-dos-init-dma cds2 (dos-policy-strict ()) ip t0
      _ <- dos-conn-enter-reading-body cds2 t0
      b2 <- dos-on-body-bytes gs cds2 65536 (wrapping-add-u64 t0 200000000)
      b3 <- dos-on-body-bytes gs cds2 1048576 (wrapping-add-u64 t0 250000000)
      tel <- dos-telemetry-snapshot gs
      _ <- dos-guard-destroy gs
      dos-verdict-is-allow b0 && dos-verdict-eq b1 (dos-reject408 ())
        && dos-verdict-is-allow b2 && dos-verdict-eq b3 (dos-reject413 ())
        && eq-u64 tel.tel-slow-post 2

  -- =====================================================================
  -- C. SLOW READ / CVE-2019-9511 DATA DRIBBLE (zero window & slow drain)
  -- =====================================================================
  ok-slow-read <- case dos-guard-new (dos-policy-strict ()) 256 of
    None -> False
    Some gs -> do
      let ip = dos-ip-v4 0x0A030101
      -- Vector 1: continuous zero-window stall >= 2s (strict) -> DosCloseImmediate
      _ <- conn-dos-init-dma cds1 (dos-policy-strict ()) ip t0
      _ <- dos-conn-enter-writing-resp cds1 t0
      z0 <- dos-on-zero-window gs cds1 t0
      z1 <- dos-on-zero-window gs cds1 (wrapping-add-u64 t0 1500000000)
      z2 <- dos-on-zero-window gs cds1 (wrapping-add-u64 t0 2000000000)
      -- Vector 2: data dribble 100 B/s (< 4096 B/s strict) -> DosCloseImmediate
      _ <- conn-dos-init-dma cds2 (dos-policy-strict ()) ip t0
      _ <- dos-conn-enter-writing-resp cds2 t0
      w0 <- dos-on-write-progress gs cds2 100 (wrapping-add-u64 t0 500000000)
      w1 <- dos-on-write-progress gs cds2 100 (wrapping-add-u64 t0 1200000000)
      tel <- dos-telemetry-snapshot gs
      _ <- dos-guard-destroy gs
      dos-verdict-is-allow z0 && dos-verdict-is-allow z1 && dos-verdict-eq z2 (dos-close-immediate ())
        && dos-verdict-is-allow w0 && dos-verdict-eq w1 (dos-close-immediate ())
        && eq-u64 tel.tel-slow-read 2

  -- =====================================================================
  -- D. IDLE KEEP-ALIVE EXHAUSTION & MAX_REQUESTS_PER_CONN
  -- =====================================================================
  ok-idle-keepalive <- do
    let pol = dos-with-idle-timeout 15000000000 3 (dos-policy-strict ())
    case dos-guard-new pol 256 of
      None -> False
      Some g -> do
        let ip = dos-ip-v4 0x0A040101
        _ <- conn-dos-init-dma cds1 pol ip t0
        _ <- dos-conn-enter-idle cds1 t0
        k0 <- dos-check-tick g cds1 (wrapping-add-u64 t0 14000000000)
        k1 <- dos-check-tick g cds1 (wrapping-add-u64 t0 15000000000)
        -- max_requests_per_conn = 3: req 1 & 2 allow, req 3 -> DosCloseAfterResp
        _ <- conn-dos-init-dma cds2 pol ip t0
        r1 <- dos-on-request-start g cds2 t0
        r2 <- dos-on-request-start g cds2 t0
        r3 <- dos-on-request-start g cds2 t0
        tel <- dos-telemetry-snapshot g
        _ <- dos-guard-destroy g
        dos-verdict-is-allow k0 && dos-verdict-eq k1 (dos-close-immediate ())
          && dos-verdict-is-allow r1 && dos-verdict-is-allow r2
          && dos-verdict-eq r3 (dos-close-after-resp ())
          && eq-u64 tel.tel-idle-timeout 1

  -- =====================================================================
  -- E. PER-IP CONN CAP, GCRA RATE FLOOD, IPv6 /64, & 10,000 SPOOFED IPs
  -- =====================================================================
  ok-per-ip-and-spoof <- case dos-guard-new (dos-policy-strict ()) 1024 of
    None -> False
    Some g -> do
      let att-ip = dos-ip-v4 0x0A050101
      let good-ip = dos-ip-v4 0x0A050102
      -- Strict: max_conns_per_ip = 32, conn_burst = 40 -> 32 open allowed, 33rd -> 429
      opened <- accept-n-same-ip g att-ip t0 32 0
      over-cap <- dos-on-accept g att-ip t0
      -- Innocent IP completely unaffected!
      innocent <- dos-on-accept g good-ip t0
      _ <- dos-on-close g good-ip
      -- Another attacker IP tests GCRA conn burst (40 allowed at t0, 41st -> 429, +50ms -> allow!)
      let flood-ip = dos-ip-v4 0x0A050103
      bursted <- accept-close-burst g flood-ip t0 40 0
      over-rate <- dos-on-accept g flood-ip t0
      recovered <- dos-on-accept g flood-ip (wrapping-add-u64 t0 50000000)
      _ <- dos-on-close g flood-ip
      -- IPv6 /64 subnet bucketing: same prefix shares bucket
      let v6a = dos-ip-v6-slash64 0x20010DB8CAFE0001
      let v6b = dos-ip-v6-slash64 0x20010DB8CAFE0001
      let v6-same = dos-ip-eq v6a v6b
      -- 10,000 spoofed random IPs into 1024-bucket table -> 0 exhaustion, evictions > 0!
      spoof-ok <- spoofed-ip-flood g 0 10000 (wrapping-add-u64 t0 sec) 0
      tel <- dos-telemetry-snapshot g
      _ <- dos-guard-destroy g
      eq-u32 opened 32 && dos-verdict-eq over-cap (dos-reject429 ())
        && dos-verdict-is-allow innocent
        && eq-u32 bursted 40 && dos-verdict-eq over-rate (dos-reject429 ())
        && dos-verdict-is-allow recovered
        && v6-same
        && eq-u32 spoof-ok 10000
        && gt-u64 tel.tel-ip-evictions 0
        && eq-u64 tel.tel-per-ip-conn-cap 1
        && eq-u64 tel.tel-per-ip-rate 1

  -- =====================================================================
  -- F. HTTP/2 RAPID RESET, CTRL FLOOD, CONTINUATION, EMPTY FRAMES, BOMB
  -- =====================================================================
  ok-h2 <- case dos-guard-new (dos-policy-strict ()) 256 of
    None -> False
    Some g -> do
      let ip = dos-ip-v4 0x0A060101
      _ <- conn-dos-init-dma cds1 (dos-policy-strict ()) ip t0
      -- Rapid Reset: burst=20, rate=10/s -> 20 allowed, 21st GOAWAY, +100ms refills 1!
      r-ok <- h2-reset-burst-loop g cds1 t0 20 0
      r-rej <- dos-on-h2-reset g cds1 t0
      r-refill <- dos-on-h2-reset g cds1 (wrapping-add-u64 t0 100000000)
      -- Control frames: 60 allowed, 61st GOAWAY
      c-ok <- h2-ctrl-burst-loop g cds1 t0 60 0
      c-rej <- dos-on-h2-ctrl g cds1 t0
      -- CONTINUATION flood: max=6 -> 6 allowed, 7th GOAWAY
      ct1 <- dos-on-h2-continuation g cds1 False
      ct2 <- dos-on-h2-continuation g cds1 False
      ct3 <- dos-on-h2-continuation g cds1 False
      ct4 <- dos-on-h2-continuation g cds1 False
      ct5 <- dos-on-h2-continuation g cds1 False
      ct6 <- dos-on-h2-continuation g cds1 False
      ct7 <- dos-on-h2-continuation g cds1 False
      -- Empty frames: max=3 -> 3 allowed, 4th GOAWAY; non-empty resets
      ef1 <- dos-on-h2-empty-frame g cds1 True
      ef2 <- dos-on-h2-empty-frame g cds1 True
      ef3 <- dos-on-h2-empty-frame g cds1 True
      ef4 <- dos-on-h2-empty-frame g cds1 True
      ef-rst <- dos-on-h2-empty-frame g cds1 False
      ef5 <- dos-on-h2-empty-frame g cds1 True
      -- Concurrent streams: 64 allowed, 65 GOAWAY
      cs-ok <- dos-check-h2-concurrent-streams g 64
      cs-rej <- dos-check-h2-concurrent-streams g 65
      -- HPACK/QPACK decompression bomb: max=16384 -> 16384 ok, +1 -> 431!
      db1 <- dos-on-decompressed-headers g cds1 16384 False
      db2 <- dos-on-decompressed-headers g cds1 1 False
      tel <- dos-telemetry-snapshot g
      _ <- dos-guard-destroy g
      eq-u32 r-ok 20 && dos-verdict-eq r-rej (dos-goaway-enhance-your-calm ()) && dos-verdict-is-allow r-refill
        && eq-u32 c-ok 60 && dos-verdict-eq c-rej (dos-goaway-enhance-your-calm ())
        && dos-verdict-is-allow ct1 && dos-verdict-is-allow ct2 && dos-verdict-is-allow ct3
        && dos-verdict-is-allow ct4 && dos-verdict-is-allow ct5 && dos-verdict-is-allow ct6
        && dos-verdict-eq ct7 (dos-goaway-enhance-your-calm ())
        && dos-verdict-is-allow ef1 && dos-verdict-is-allow ef2 && dos-verdict-is-allow ef3
        && dos-verdict-eq ef4 (dos-goaway-enhance-your-calm ())
        && dos-verdict-is-allow ef-rst && dos-verdict-is-allow ef5
        && dos-verdict-is-allow cs-ok && dos-verdict-eq cs-rej (dos-goaway-enhance-your-calm ())
        && dos-verdict-is-allow db1 && dos-verdict-eq db2 (dos-reject431 ())
        && eq-u64 tel.tel-h2-flood 5
        && eq-u64 tel.tel-header-bomb 1

  -- =====================================================================
  -- G. QUIC INITIAL FLOOD -> AUTO STATELESS RETRY ACTIVATION & DRAIN
  -- =====================================================================
  ok-quic <- case dos-guard-new (dos-policy-strict ()) 512 of
    None -> False
    Some g -> do
      -- Strict: max_handshakes=128, retry_threshold_pct=20% -> 26 handshakes activates Retry!
      n25 <- quic-initial-loop g 0 25 t0 0
      r-before <- dos-should-require-quic-retry g
      -- 26th pushes in_flight to 26 (26*100=2600 >= 128*20=2560) -> activates Retry!
      v26 <- dos-on-quic-initial g (dos-ip-v4 0x0C001000) t0 False
      r-after <- dos-should-require-quic-retry g
      -- 27th without token rejected (must send Stateless Retry); with valid token allowed!
      v27-no-tok <- dos-on-quic-initial g (dos-ip-v4 0x0C001001) t0 False
      v27-with-tok <- dos-on-quic-initial g (dos-ip-v4 0x0C001002) t0 True
      -- Drain 2 handshakes (27 -> 25) -> Retry automatically deactivates!
      _ <- quic-done-loop g 2
      r-drained <- dos-should-require-quic-retry g
      tel <- dos-telemetry-snapshot g
      _ <- dos-guard-destroy g
      eq-u32 n25 25 && not r-before && dos-verdict-is-allow v26 && r-after
        && dos-verdict-eq v27-no-tok (dos-close-immediate ())
        && dos-verdict-is-allow v27-with-tok
        && not r-drained
        && ge-u64 tel.tel-quic-retry-triggered 2

  -- =====================================================================
  -- H. WEBSOCKET FRAGMENTATION & MESSAGE BOMB
  -- =====================================================================
  ok-ws <- case dos-guard-new (dos-policy-strict ()) 256 of
    None -> False
    Some g -> do
      let ip = dos-ip-v4 0x0A080101
      _ <- conn-dos-init-dma cds1 (dos-policy-strict ()) ip t0
      -- Oversized single frame (> 16384B) -> DosCloseImmediate
      w-big <- dos-on-ws-fragment g cds1 16385 True
      -- 16 small fragments allowed, 17th -> DosCloseImmediate
      fr-ok <- ws-frag-loop g cds1 100 16 0
      fr-rej <- dos-on-ws-fragment g cds1 100 False
      -- Message bytes bomb: 16 x 16384 = 262144 allowed? No, test > 262144 via custom 32 frags
      let pol2 = dos-with-ws-limits 32768 65536 32 (dos-policy-strict ())
      _ <- dos-guard-set-policy g pol2
      _ <- conn-dos-init-dma cds2 pol2 ip t0
      m1 <- dos-on-ws-fragment g cds2 32768 False
      m2 <- dos-on-ws-fragment g cds2 32768 False
      m3 <- dos-on-ws-fragment g cds2 1 True
      tel <- dos-telemetry-snapshot g
      _ <- dos-guard-destroy g
      dos-verdict-eq w-big (dos-close-immediate ())
        && eq-u32 fr-ok 16 && dos-verdict-eq fr-rej (dos-close-immediate ())
        && dos-verdict-is-allow m1 && dos-verdict-is-allow m2
        && dos-verdict-eq m3 (dos-close-immediate ())
        && eq-u64 tel.tel-ws-flood 3

  -- =====================================================================
  -- I. ADAPTIVE 90% OVERLOAD SHEDDING & HTTP/1.1 REJECTION RESPONSES
  -- =====================================================================
  ok-shed-and-wire <- do
    let pol = dos-with-overload-shed 90 (dos-with-max-conns 100 100 (dos-policy-default ()))
    case dos-guard-new pol 512 of
      None -> False
      Some g -> do
        n90 <- open-distinct-ips g 0 90 t0 0
        v91 <- dos-on-accept g (dos-ip-v4 0x0D009999) t0
        tel <- dos-telemetry-snapshot g
        _ <- dos-guard-destroy g
        w408 <- dos-write-rejection-http1-dma (dos-reject408 ()) tx-buf 0 256
        ok408 <- gt-u32 w408 0 && dma-contains-str tx-buf w408 "HTTP/1.1 408 Request Timeout"
        w413 <- dos-write-rejection-http1-dma (dos-reject413 ()) tx-buf 0 256
        ok413 <- gt-u32 w413 0 && dma-contains-str tx-buf w413 "HTTP/1.1 413 Content Too Large"
        w429 <- dos-write-rejection-http1-dma (dos-reject429 ()) tx-buf 0 256
        ok429 <- gt-u32 w429 0 && dma-contains-str tx-buf w429 "HTTP/1.1 429 Too Many Requests" && dma-contains-str tx-buf w429 "Retry-After: 1"
        w431 <- dos-write-rejection-http1-dma (dos-reject431 ()) tx-buf 0 256
        ok431 <- gt-u32 w431 0 && dma-contains-str tx-buf w431 "HTTP/1.1 431 Request Header Fields Too Large"
        w503 <- dos-write-rejection-http1-dma (dos-reject503 ()) tx-buf 0 256
        ok503 <- gt-u32 w503 0 && dma-contains-str tx-buf w503 "HTTP/1.1 503 Service Unavailable" && dma-contains-str tx-buf w503 "Retry-After: 1"
        eq-u32 n90 90 && dos-verdict-eq v91 (dos-reject503 ()) && eq-u64 tel.tel-load-shed 1
          && ok408 && ok413 && ok429 && ok431 && ok503

  -- =====================================================================
  -- J. HASHDoS KEYED SEED DIVERGENCE VIA `EntropyOps`
  -- =====================================================================
  ok-hashdos <- test-entropy-seed-divergence

  _ <- engine-dma-free slab 8192
  if not ok-slowloris then 11
    else if not ok-slow-post then 12
    else if not ok-slow-read then 13
    else if not ok-idle-keepalive then 14
    else if not ok-per-ip-and-spoof then 15
    else if not ok-h2 then 16
    else if not ok-quic then 17
    else if not ok-ws then 18
    else if not ok-shed-and-wire then 19
    else if not ok-hashdos then 20
    else 0
"#;
    build_and_run_leak_checked("adversarial-suite", src, 0);
}

// =========================================================================
// 3. Live Unified `Net.Http.Server` DoS Protection Test
//    Slowloris -> 408 Request Timeout + Close
//    Oversized Header Bomb -> 431 Request Header Fields Too Large + Close
//    Legitimate Fast Client -> 200 OK ("Hello, World!")
//    Accurate `http-server-dos-telemetry` counters!
// =========================================================================

#[test]
fn engine_security_dos_live_unified_server_protection() {
    let src = r#"
import data/bool
import data/bytes
import data/core
import data/machine
import data/nat
import data/option
import data/result
import data/string
import engine/reactor/darwin
import engine/security/dos
import engine/types
import net/http/router
import net/http/server
import prim/atomic

foreign import ccall "usleep" c-usleep: U32 -> [IO] I32

copy-str-dma: String -> I64 -> [MVar] U32
copy-str-dma s dst = do
  let b = string-to-bytes s
  let n = bytes-len b
  _ <- copy-bytes-loop b 0 dst n
  wrapping-i64-to-u32 (bytes-len-i64 b)

copy-bytes-loop: Bytes -> Nat -> I64 -> Nat -> [MVar] Unit
copy-bytes-loop b i dst n =
  if i >= n then ()
  else if i < bytes-len b then do
    _ <- raw-store-u8 (wrapping-add-i64 dst (nat-to-i64 i)) (bytes-get-u8 b i)
    copy-bytes-loop b (i + 1) dst n
  else ()

fill-byte-dma: I64 -> U32 -> U32 -> U8 -> [MVar] Unit
fill-byte-dma dst i n b =
  if ge-u32 i n then ()
  else do
    _ <- raw-store-u8 (wrapping-add-i64 dst (u32-to-i64 i)) b
    fill-byte-dma dst (wrapping-add-u32 i 1) n b

dma-contains-at: I64 -> U32 -> Bytes -> Nat -> Nat -> [MVar] Bool
dma-contains-at hay pos needle i n =
  if i >= n then True
  else if i < bytes-len needle then do
    hb <- raw-load-u8 (wrapping-add-i64 hay (u32-to-i64 (wrapping-add-u32 pos (wrapping-i64-to-u32 (nat-to-i64 i)))))
    if ne-u8 hb (bytes-get-u8 needle i) then False
      else dma-contains-at hay pos needle (i + 1) n
  else False

dma-contains-loop: I64 -> U32 -> U32 -> Bytes -> Nat -> [MVar] Bool
dma-contains-loop hay pos limit needle n =
  if gt-u32 pos limit then False
  else if dma-contains-at hay pos needle 0 n then True
  else dma-contains-loop hay (wrapping-add-u32 pos 1) limit needle n

dma-contains-str: I64 -> U32 -> String -> [MVar] Bool
dma-contains-str hay hlen s =
  let nb = string-to-bytes s in
  let n = bytes-len nb in
  let n32 = wrapping-i64-to-u32 (bytes-len-i64 nb) in
  if eq-u32 n32 0 then True
  else if lt-u32 hlen n32 then False
  else dma-contains-loop hay 0 (wrapping-sub-u32 hlen n32) nb n

tcp-send-all: HttpServer -> Fd -> I64 -> U32 -> U32 -> U32 -> [IO, MVar] Bool
tcp-send-all srv cfd src off len tries =
  if ge-u32 off len then True
  else if eq-u32 tries 0 then False
  else do
    _ <- http-server-worker-tick srv 0 0
    nw <- darwin-send-dma cfd (wrapping-add-i64 src (u32-to-i64 off)) (wrapping-sub-u32 len off)
    if gt-i32 nw 0 then
      tcp-send-all srv cfd src (wrapping-add-u32 off (wrapping-i32-to-u32 nw)) len tries
      else do
        _ <- c-usleep 1000
        tcp-send-all srv cfd src off len (wrapping-sub-u32 tries 1)

tcp-recv-until-close: HttpServer -> Fd -> I64 -> U32 -> U32 -> String -> U32 -> [IO, MVar] U32
tcp-recv-until-close srv cfd dst cur cap needle tries =
  if (gt-u32 cur 0 && dma-contains-str dst cur needle) || eq-u32 tries 0 then cur
  else do
    _ <- http-server-worker-tick srv 0 0
    nr <- darwin-recv-dma cfd (wrapping-add-i64 dst (u32-to-i64 cur)) (saturating-sub-u32 cap cur)
    if gt-i32 nr 0 then
      tcp-recv-until-close srv cfd dst (wrapping-add-u32 cur (wrapping-i32-to-u32 nr)) cap needle tries
      else if eq-i32 nr 0 then cur
      else do
        _ <- c-usleep 2000
        tcp-recv-until-close srv cfd dst cur cap needle (wrapping-sub-u32 tries 1)

main: [IO, MVar] Int
main =
  let b0 = router-builder-new () in
  case router-add b0 route-method-get "/plaintext" 1 of
    Err _ -> 10
    Ok b1 -> case router-freeze b1 of
      Err _ -> 11
      Ok router ->
        -- Tuned strict DoS policy: 80ms header timeout, 30ms grace, 2048B max header bytes
        let dos-pol0 = dos-with-min-header-rate 1024 2048 16 1024 (dos-policy-strict ()) in
        let dos-pol = dos-with-header-timeout 80000000 30000000 dos-pol0 in
        let cfg = server-config-with-dos-policy dos-pol (http-server-config-default ()) in
        case http-server-new cfg router of
          Err _ -> do
            _ <- router-destroy router
            12
          Ok srv -> do
            _ <- http-server-bind-inline-route srv 1 200 "text/plain" "Hello, World!"
            port <- http-server-port srv
            buf-u <- engine-dma-alloc 32768 4096
            let tx-buf = wrapping-u64-to-i64 buf-u
            let rx-buf = wrapping-add-i64 tx-buf 16384

            -- 1. Slowloris attacker: sends partial header and stalls past 80ms -> 408 Request Timeout!
            ok-slowloris <- case darwin-tcp-connect-nonblock ipv4-loopback port of
              Err _ -> False
              Ok cfd -> do
                let partial = "GET /plaintext HTTP/1.1\r\nX-Slow: a"
                n <- copy-str-dma partial tx-buf
                _ <- tcp-send-all srv cfd tx-buf 0 n 40
                got <- tcp-recv-until-close srv cfd rx-buf 0 8192 "408 Request Timeout" 120
                _ <- darwin-close-fd cfd
                dma-contains-str rx-buf got "HTTP/1.1 408 Request Timeout"
                  && dma-contains-str rx-buf got "Connection: close"

            -- 2. Oversized-header attacker: sends 2500B header (> 2048B limit) -> 431!
            ok-bomb <- case darwin-tcp-connect-nonblock ipv4-loopback port of
              Err _ -> False
              Ok cfd -> do
                let pfx = "GET /plaintext HTTP/1.1\r\nHost: localhost\r\nX-Bomb: "
                np <- copy-str-dma pfx tx-buf
                _ <- fill-byte-dma (wrapping-add-i64 tx-buf (u32-to-i64 np)) 0 2500 65
                _ <- copy-str-dma "\r\n\r\n" (wrapping-add-i64 tx-buf (u32-to-i64 (wrapping-add-u32 np 2500)))
                let total = wrapping-add-u32 np 2504
                _ <- tcp-send-all srv cfd tx-buf 0 total 40
                got <- tcp-recv-until-close srv cfd rx-buf 0 8192 "431 Request Header Fields Too Large" 120
                _ <- darwin-close-fd cfd
                dma-contains-str rx-buf got "HTTP/1.1 431 Request Header Fields Too Large"
                  && dma-contains-str rx-buf got "Connection: close"

            -- 3. Legitimate client: fast valid GET /plaintext -> 200 OK ("Hello, World!")!
            ok-legit <- case darwin-tcp-connect-nonblock ipv4-loopback port of
              Err _ -> False
              Ok cfd -> do
                let req = "GET /plaintext HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
                n <- copy-str-dma req tx-buf
                _ <- tcp-send-all srv cfd tx-buf 0 n 40
                got <- tcp-recv-until-close srv cfd rx-buf 0 8192 "Hello, World!" 120
                _ <- darwin-close-fd cfd
                dma-contains-str rx-buf got "HTTP/1.1 200 OK"
                  && dma-contains-str rx-buf got "Hello, World!"

            tel <- http-server-dos-telemetry srv
            st <- http-server-stats srv
            _ <- engine-dma-free buf-u 32768
            _ <- http-server-destroy srv
            _ <- router-destroy router
            if not ok-slowloris then 21
              else if not ok-bomb then 22
              else if not ok-legit then 23
              else if eq-u64 tel.tel-slowloris 0 then 24
              else if eq-u64 tel.tel-header-bomb 0 then 25
              else if eq-u64 st.stats-h1-requests 0 then 26
              else 0
"#;
    build_and_run_leak_checked("live-server", src, 0);
}

// =========================================================================
// 4. Steady-State 100,000-Check Hot Loop:
//    `dos-on-accept` + `dos-on-header-bytes` + `dos-on-request-start` +
//    `dos-on-body-bytes` + `dos-on-write-progress` + `dos-on-close`
//    Asserting allocs == 0, atomic_rc == 0, and CINCH_LEAK_CHECK=1 (leaked=0)
// =========================================================================

#[test]
fn engine_security_dos_100000_hot_checks_zero_alloc_zero_atomic_rc() {
    let src = r#"
import data/bool
import data/machine
import data/option
import engine/security/dos
import engine/types

#[no-alloc]
hot-loop: DosGuard -> DosPolicy -> I64 -> U32 -> U32 -> U64 -> U32 -> [MVar] U32
hot-loop g pol cds i n now-ns acc =
  if ge-u32 i n then acc
  else do
    let ip = dos-ip-v4 (wrapping-add-u32 0x0A000001 (bit-and-u32 i 511))
    let t = wrapping-add-u64 now-ns (wrapping-mul-u64 (u32-to-u64 i) 100000)
    v0 <- dos-on-accept g ip t
    _ <- conn-dos-init-dma cds pol ip t
    v1 <- dos-on-header-bytes g cds 128 6 28 t
    v2 <- dos-on-request-start g cds t
    v3 <- dos-on-body-bytes g cds 512 t
    v4 <- dos-on-write-progress g cds 1024 t
    _ <- dos-on-close g ip
    let ok = (if dos-verdict-is-allow v0 then
      if dos-verdict-is-allow v1 then
        if dos-verdict-is-allow v2 then
          if dos-verdict-is-allow v3 then
            if dos-verdict-is-allow v4 then (1: U32) else 0
          else 0
        else 0
      else 0
    else 0)
    hot-loop g pol cds (wrapping-add-u32 i 1) n now-ns (wrapping-add-u32 acc ok)

main: [IO, MVar] Int
main =
  let pol = dos-with-per-ip-limits 64 1000000 1000000 1000000 1000000 (dos-policy-default ()) in
  case dos-guard-new pol 2048 of
    None -> 10
    Some g -> do
      slab <- engine-dma-alloc 4096 4096
      let cds = wrapping-u64-to-i64 slab
      -- Warm up 64 iterations
      _ <- hot-loop g pol cds 0 64 1000000000 0
      -- Reset thread allocation & atomic RC counters, run 100,000 full cycles!
      _ <- engine-thread-counters-reset ()
      ok-count <- hot-loop g pol cds 0 100000 20000000000 0
      allocs <- engine-thread-alloc-count ()
      atomic-rc <- engine-thread-atomic-rc-count ()
      active-end <- dos-guard-active-conns g
      _ <- engine-dma-free slab 4096
      _ <- dos-guard-destroy g
      if ne-u32 ok-count 100000 then 21
        else if ne-u64 allocs 0 then 22
        else if ne-u64 atomic-rc 0 then 23
        else if ne-u32 active-end 0 then 24
        else 0
"#;
    build_and_run_leak_checked("100k-zero-alloc", src, 0);
}
