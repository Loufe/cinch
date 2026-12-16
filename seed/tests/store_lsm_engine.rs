//! Integration tests for Wave 6 NVMe-Native LSM Storage Engine (`Store.Lsm.MemTable`,
//! `Store.Lsm.Compaction`, and `Store.Lsm.Engine`):
//!
//!   1. Stdlib package manifest registration (`packages/stdlib/package.toml`),
//!      canonical documentation, and `#[no-alloc]` hot-path safety audit.
//!   2. Full LSM lifecycle test: `put` / `overwrite` / `delete` / tombstone
//!      non-resurrection across L0 -> L1 -> L2 compactions, sorted range scans
//!      spanning MemTable + multiple SSTable levels, `BlockedBloom` negative-
//!      lookup skipping, `S3FifoPool` page cache hits, and Castagnoli CRC32C
//!      tamper detection.
//!   3. **5,000-Seed Deterministic Crash + Compaction Chaos Suite**:
//!      randomized sequences of `put`, `overwrite`, `delete`, `flush`, `compact`,
//!      `crash_clean`, `crash_torn_wal_tail`, and `lsm-recover` over `Engine.Sim`
//!      -> asserts 100% exact equality against a reference linear KV model across
//!      all 5,000 seeds (zero lost committed writes, zero resurrected deleted
//!      keys, zero corruptions).
//!   4. Live macOS `F_NOCACHE` disk persistence + reopen recovery + steady-state
//!      50,000 point-lookup loop (MemTable + S3-FIFO/Bloom/SSTable cache hits)
//!      asserting p99 lookup < 250 us, `allocs == 0`, `atomic_rc == 0`, and
//!      `CINCH_RC_DEBUG=1 CINCH_LEAK_CHECK=1` (`leaked=0`).
//!
//! Routed through `common::drive_with_profile` / `common::drive_with_profile_opts` /
//! `common::check_interfaces` so the exact same suite runs against both the
//! Rust seed and the Stage 3 self-hosted compiler.

mod common;

use cinch::check::StageMode;
use cinch::core::TargetProfile;
use cinch::driver::{DriverOptions, Mode, Package};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

const STORE_LSM_MEMTABLE: &str = include_str!("../../packages/stdlib/store/lsm/mem-table.cinch");
const STORE_LSM_COMPACTION: &str = include_str!("../../packages/stdlib/store/lsm/compaction.cinch");
const STORE_LSM_ENGINE: &str = include_str!("../../packages/stdlib/store/lsm/engine.cinch");
const STDLIB_PKG: &str = include_str!("../../packages/stdlib/package.toml");

fn fresh_dir(tag: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "cinch-store-lsm-engine-{tag}-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn build_and_run_leak_checked(tag: &str, src: &str, expected_code: i32) -> (String, String) {
    let dir = fresh_dir(tag);
    std::fs::write(dir.join("Main.cinch"), src).expect("write Main.cinch");
    let exe = dir.join(format!("lsm-engine-{tag}"));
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
        .env("CINCH_HEAP_LIMIT", "1024M")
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
// 1. Manifest registration, documentation & #[no-alloc] hot-path audit
// =========================================================================

#[test]
fn store_lsm_engine_manifest_docs_and_no_alloc_check() {
    let pkg = Package::parse(STDLIB_PKG).expect("parse packages/stdlib/package.toml");
    for (name, path) in [
        ("Store.Lsm.MemTable", "Store/Lsm/MemTable.cinch"),
        ("Store.Lsm.Compaction", "Store/Lsm/Compaction.cinch"),
        ("Store.Lsm.Engine", "Store/Lsm/Engine.cinch"),
    ] {
        let entry = pkg
            .modules
            .iter()
            .find(|m| m.name == name)
            .unwrap_or_else(|| panic!("{name} missing from packages/stdlib/package.toml modules"));
        assert_eq!(entry.path, path);
    }

    common::assert_documented("Store.Lsm.MemTable", STORE_LSM_MEMTABLE);
    common::assert_documented("Store.Lsm.Compaction", STORE_LSM_COMPACTION);
    common::assert_documented("Store.Lsm.Engine", STORE_LSM_ENGINE);

    let src = r#"
import data/bool
import data/machine
import data/option
import engine/types
import prim/atomic
import store/lsm/bloom
import store/lsm/buffer-pool
import store/lsm/mem-table
import store/lsm/compaction
import store/lsm/engine

-- Compile-time #[no-alloc] audit across MemTable, Compaction, and Engine hot paths.
#[no-alloc]
audit-lsm-no-alloc: LsmMemTable -> LsmEngine -> I64 -> I64 -> I64 -> [MVar] U32
audit-lsm-no-alloc mt eng kbuf vbuf obuf = do
  _k0 <- raw-store-u64 kbuf 0x303030305F79656B
  _v0 <- raw-store-u64 vbuf 0x1122334455667788
  r1 <- memtable-put-raw mt kbuf 8 vbuf 8 1
  _v1 <- raw-store-u64 vbuf 0xAABBCCDDEEFF0011
  r2 <- memtable-put-raw mt kbuf 8 vbuf 8 5
  r3 <- memtable-delete-raw mt kbuf 8 9
  -- Snapshot point lookups at read_seq = 1, 5, 9, 100
  lk1 <- memtable-get-raw mt kbuf 8 1
  lk5 <- memtable-get-raw mt kbuf 8 5
  lk9 <- memtable-get-raw mt kbuf 8 9
  lk100 <- memtable-get-raw mt kbuf 8 100
  ok-snap <- if eq-u32 lk1.ml-status mt-status-found then
      if eq-u64 (raw-load-u64 lk1.ml-val-addr) 0x1122334455667788 then
        if eq-u32 lk5.ml-status mt-status-found then
          if eq-u64 (raw-load-u64 lk5.ml-val-addr) 0xAABBCCDDEEFF0011 then
            if eq-u32 lk9.ml-status mt-status-tombstone then
              eq-u32 lk100.ml-status mt-status-tombstone
            else eq-u32 0 1
          else eq-u32 0 1
        else eq-u32 0 1
      else eq-u32 0 1
    else eq-u32 0 1
  -- Ordered iteration: (key, 9) -> (key, 5) -> (key, 1)
  it0 <- memtable-iter-first mt
  s0 <- memtable-iter-seq it0
  it1 <- memtable-iter-next it0
  s1 <- memtable-iter-seq it1
  it2 <- memtable-iter-next it1
  s2 <- memtable-iter-seq it2
  it3 <- memtable-iter-next it2
  ok-iter <- if eq-u64 s0 9 then
      if eq-u64 s1 5 then
        if eq-u64 s2 1 then not (memtable-iter-valid it3)
        else eq-u32 0 1
      else eq-u32 0 1
    else eq-u32 0 1
  -- Approx bytes & O(1) freeze
  ab <- memtable-approx-bytes mt
  _fz <- memtable-freeze mt
  r4 <- memtable-put-raw mt kbuf 8 vbuf 8 12
  ok-fz <- if memtable-is-frozen mt then eq-u32 r4 mt-err-frozen
    else eq-u32 0 1
  -- Engine #[no-alloc] cached lookup fast path
  act <- lsm-active-memtable eng
  _ins <- memtable-put-raw act kbuf 8 vbuf 8 7
  glk <- lsm-get-cached-raw eng kbuf 8 obuf 64
  ok-eng <- if eq-u32 glk.lg-status lsm-status-found then
      if eq-u32 glk.lg-val-len 8 then eq-u64 (raw-load-u64 obuf) 0xAABBCCDDEEFF0011
      else eq-u32 0 1
    else eq-u32 0 1
  if ne-u32 r1 mt-ok then 1
    else if ne-u32 r2 mt-ok then 1
    else if ne-u32 r3 mt-ok then 1
    else if not ok-snap then 2
    else if not ok-iter then 3
    else if eq-u64 ab 0 then 4
    else if not ok-fz then 5
    else if not ok-eng then 6
    else 0

main: [IO, MVar] Int
main = do
  mt <- memtable-new 32768
  dma <- engine-dma-alloc 4096 4096
  if not (memtable-is-valid mt) || eq-u64 dma 0 then 99
    else do
      cfg <- lsm-config-default ()
      case lsm-engine-new (fd-of 0) (fd-of 1) cfg of
        None -> do
          _0 <- memtable-destroy mt
          _1 <- engine-dma-free dma 4096
          98
        Some eng -> do
          let kbuf = wrapping-u64-to-i64 dma
          let vbuf = wrapping-add-i64 kbuf 128
          let obuf = wrapping-add-i64 kbuf 256
          _rst <- engine-thread-counters-reset ()
          rc <- audit-lsm-no-alloc mt eng kbuf vbuf obuf
          allocs <- engine-thread-alloc-count ()
          atomic-rcs <- engine-thread-atomic-rc-count ()
          _d0 <- lsm-engine-destroy eng
          _d1 <- memtable-destroy mt
          _d2 <- engine-dma-free dma 4096
          if ne-u32 rc 0 then int-from-i64 (u32-to-i64 rc)
            else if ne-u64 allocs 0 then 20
            else if ne-u64 atomic-rcs 0 then 21
            else 0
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
    .expect("Store.Lsm.{MemTable,Compaction,Engine} typecheck cleanly with #[no-alloc]");
    let ifaces = common::check_interfaces(&dir, "Main.cinch").expect("check_interfaces");
    assert!(ifaces.iter().any(|i| i.module == "Main"));
    let _ = std::fs::remove_dir_all(&dir);

    build_and_run_leak_checked("manifest-docs-no-alloc", src, 0);
}

// =========================================================================
// 2. Full LSM lifecycle: L0->L1->L2 tombstone non-resurrection, range scans,
//    Bloom negative skips, S3-FIFO cache hits, and CRC32C tamper detection
// =========================================================================

#[test]
fn store_lsm_full_lifecycle_compaction_scan_bloom_cache_and_tamper() {
    let src = r#"
import data/bool
import data/bytes
import data/machine
import data/option
import data/result
import data/mutable/hash-table
import data/mutable/var
import engine/sim
import engine/sim/faults
import engine/types
import prim/atomic
import store/lsm/bloom
import store/lsm/buffer-pool
import store/lsm/mem-table
import store/lsm/compaction
import store/lsm/engine
import store/wal/engine

-- Write fixed 8-byte sortable ASCII key "k0000000" .. "k0009999" into `buf`.
#[no-alloc]
write-key: I64 -> U32 -> [MVar] Unit
write-key buf idx = do
  let d3 = div-u32 idx 1000
  let r3 = rem-u32 idx 1000
  let d2 = div-u32 r3 100
  let r2 = rem-u32 r3 100
  let d1 = div-u32 r2 10
  let d0 = rem-u32 r2 10
  _0 <- raw-store-u8 buf 107
  _1 <- raw-store-u8 (wrapping-add-i64 buf 1) 48
  _2 <- raw-store-u8 (wrapping-add-i64 buf 2) 48
  _3 <- raw-store-u8 (wrapping-add-i64 buf 3) 48
  _4 <- raw-store-u8 (wrapping-add-i64 buf 4) (wrapping-add-u8 48 (wrapping-u32-to-u8 d3))
  _5 <- raw-store-u8 (wrapping-add-i64 buf 5) (wrapping-add-u8 48 (wrapping-u32-to-u8 d2))
  _6 <- raw-store-u8 (wrapping-add-i64 buf 6) (wrapping-add-u8 48 (wrapping-u32-to-u8 d1))
  raw-store-u8 (wrapping-add-i64 buf 7) (wrapping-add-u8 48 (wrapping-u32-to-u8 d0))

-- Insert keys [i .. end) with value = base + i.
put-range: forall (r: Region). LsmStorageOps r -> LsmEngine -> I64 -> I64 -> U32 -> U32 -> U64 -> [IO, IO r, MVar, Mut r] Bool
put-range ops eng kbuf vbuf i end base =
  if ge-u32 i end then True
  else do
    _k <- write-key kbuf i
    _v <- raw-store-u64 vbuf (wrapping-add-u64 base (u32-to-u64 i))
    rc <- lsm-put-raw ops eng kbuf 8 vbuf 8
    if ne-u32 rc lsm-ok then False
      else put-range ops eng kbuf vbuf (wrapping-add-u32 i 1) end base

-- Delete keys [i .. end).
del-range: forall (r: Region). LsmStorageOps r -> LsmEngine -> I64 -> U32 -> U32 -> [IO, IO r, MVar, Mut r] Bool
del-range ops eng kbuf i end =
  if ge-u32 i end then True
  else do
    _k <- write-key kbuf i
    rc <- lsm-delete-raw ops eng kbuf 8
    if ne-u32 rc lsm-ok then False
      else del-range ops eng kbuf (wrapping-add-u32 i 1) end

-- Verify keys [i .. end) have exact value = base + idx.
check-present-range: forall (r: Region). LsmStorageOps r -> LsmEngine -> I64 -> I64 -> U32 -> U32 -> U64 -> [IO, IO r, MVar, Mut r] Bool
check-present-range ops eng kbuf obuf i end base =
  if ge-u32 i end then True
  else do
    _k <- write-key kbuf i
    r <- lsm-get-raw ops eng kbuf 8 obuf 64
    if ne-u32 r.lg-status lsm-status-found || ne-u32 r.lg-val-len 8 then False
      else if ne-u64 (raw-load-u64 obuf) (wrapping-add-u64 base (u32-to-u64 i)) then False
      else check-present-range ops eng kbuf obuf (wrapping-add-u32 i 1) end base

-- Verify keys [i .. end) are NOT FOUND.
check-absent-range: forall (r: Region). LsmStorageOps r -> LsmEngine -> I64 -> I64 -> U32 -> U32 -> [IO, IO r, MVar, Mut r] Bool
check-absent-range ops eng kbuf obuf i end =
  if ge-u32 i end then True
  else do
    _k <- write-key kbuf i
    r <- lsm-get-raw ops eng kbuf 8 obuf 64
    if ne-u32 r.lg-status lsm-status-not-found then False
      else check-absent-range ops eng kbuf obuf (wrapping-add-u32 i 1) end

-- Probe absent odd keys "k0000001", "k0000003", ... inside SSTable [k0000000..k0000400] range.
probe-bloom-negatives: forall (r: Region). LsmStorageOps r -> LsmEngine -> I64 -> I64 -> U32 -> U32 -> [IO, IO r, MVar, Mut r] Bool
probe-bloom-negatives ops eng kbuf obuf i end =
  if ge-u32 i end then True
  else do
    _k <- write-key kbuf (wrapping-add-u32 (wrapping-shl-u32 i 1) 1)
    r <- lsm-get-raw ops eng kbuf 8 obuf 64
    if ne-u32 r.lg-status lsm-status-not-found then False
      else probe-bloom-negatives ops eng kbuf obuf (wrapping-add-u32 i 1) end

-- Put even keys 0, 2, 4, ..., 2*(n-1).
put-even-keys: forall (r: Region). LsmStorageOps r -> LsmEngine -> I64 -> I64 -> U32 -> U32 -> U64 -> [IO, IO r, MVar, Mut r] Bool
put-even-keys ops eng kbuf vbuf i n base =
  if ge-u32 i n then True
  else do
    let k = wrapping-shl-u32 i 1
    _k <- write-key kbuf k
    _v <- raw-store-u64 vbuf (wrapping-add-u64 base (u32-to-u64 k))
    rc <- lsm-put-raw ops eng kbuf 8 vbuf 8
    if ne-u32 rc lsm-ok then False
      else put-even-keys ops eng kbuf vbuf (wrapping-add-u32 i 1) n base

run-lifecycle: forall (r: Region). I64 -> [IO, IO r, MVar, Mut r] U32
run-lifecycle scratch = do
  let kbuf = scratch
  let vbuf = wrapping-add-i64 scratch 64
  let obuf = wrapping-add-i64 scratch 128
  let sbuf = wrapping-add-i64 scratch 256
  let ebuf = wrapping-add-i64 scratch 320
  w <- sim-world-new 0x123456789ABCDEF0 faults-clean
  wal-fd <- sim-disk-open w 4096 4096
  man-fd <- sim-disk-open w 4096 16
  sst-map <- hash-table-new ()
  ops <- lsm-sim-storage-ops w 4096 1024 sst-map
  let cfg = LsmConfig 65536 60000 64 4 4 64 4194304 16384 1
  case lsm-engine-new wal-fd man-fd cfg of
    None -> 1
    Some eng -> do
      e-init <- lsm-engine-init ops eng
      case io-error-is-ok e-init of
        False -> do
          _ <- lsm-engine-destroy eng
          2
        True -> do
          -- Phase 1: Put keys 0..29 (base 1000) -> flush to L0 -> compact L0->L1 -> compact L1->L2!
          ok1 <- put-range ops eng kbuf vbuf 0 30 1000
          fl1 <- lsm-flush ops eng
          c1 <- lsm-compact ops eng
          c2 <- lsm-compact ops eng
          case not ok1 || ne-u32 fl1 lsm-ok || ne-u32 c1.cres-status compact-ok || ne-u32 c2.cres-status compact-ok of
            True -> do
              _ <- lsm-engine-destroy eng
              3
            False ->
              case ne-u32 (lsm-level-table-count eng 2) 1 || ne-u32 (lsm-level-table-count eng 0) 0 || ne-u32 (lsm-level-table-count eng 1) 0 of
                True -> do
                  _ <- lsm-engine-destroy eng
                  4
                False -> do
                  -- Phase 2: Delete keys 10..19 AND overwrite keys 0..4 (base 2000) -> flush to L0 -> compact L0->L1!
                  ok2 <- del-range ops eng kbuf 10 20 && put-range ops eng kbuf vbuf 0 5 2000
                  fl2 <- lsm-flush ops eng
                  c3 <- lsm-compact ops eng
                  case not ok2 || ne-u32 fl2 lsm-ok || ne-u32 c3.cres-status compact-ok of
                    True -> do
                      _ <- lsm-engine-destroy eng
                      5
                    False ->
                      case ne-u64 c3.cres-tombstones-dropped 0 || ne-u32 (lsm-level-table-count eng 1) 1 of
                        True -> do
                          _ <- lsm-engine-destroy eng
                          6
                        False -> do
                          chk2 <- check-present-range ops eng kbuf obuf 0 5 2000 && check-present-range ops eng kbuf obuf 5 10 1000 && check-absent-range ops eng kbuf obuf 10 20 && check-present-range ops eng kbuf obuf 20 30 1000
                          case not chk2 of
                            True -> do
                              _ <- lsm-engine-destroy eng
                              7
                            False -> do
                              -- Phase 3: Compact L1->L2 (bottommost!): tombstones delete L2 keys 10..19 AND are GC'd!
                              c4 <- lsm-compact ops eng
                              case ne-u32 c4.cres-status compact-ok || ne-u64 c4.cres-tombstones-dropped 10 of
                                True -> do
                                  _ <- lsm-engine-destroy eng
                                  8
                                False -> do
                                  chk3 <- check-present-range ops eng kbuf obuf 0 5 2000 && check-present-range ops eng kbuf obuf 5 10 1000 && check-absent-range ops eng kbuf obuf 10 20 && check-present-range ops eng kbuf obuf 20 30 1000
                                  case not chk3 of
                                    True -> do
                                      _ <- lsm-engine-destroy eng
                                      9
                                    False -> do
                                      -- Phase 4: Cross-level sorted Range Scan spanning L2 + L0 + Active MemTable!
                                      ok4a <- put-range ops eng kbuf vbuf 12 16 3000
                                      fl4 <- lsm-flush ops eng
                                      ok4b <- del-range ops eng kbuf 22 25
                                      _k14 <- write-key kbuf 14
                                      _v14 <- raw-store-u64 vbuf 9999
                                      rc14 <- lsm-put-raw ops eng kbuf 8 vbuf 8
                                      case not ok4a || ne-u32 fl4 lsm-ok || not ok4b || ne-u32 rc14 lsm-ok of
                                        True -> do
                                          _ <- lsm-engine-destroy eng
                                          10
                                        False -> do
                                          _ws <- write-key sbuf 3
                                          _we <- write-key ebuf 25
                                          scan-bad <- var-new False
                                          prev-k <- var-new (0: U64)
                                          sum-v <- var-new (0: U64)
                                          scanned <- lsm-range-scan-raw ops eng sbuf 8 ebuf 8 (\ka kl va vl _sq ->
                                            if ne-u32 kl 8 || ne-u32 vl 8 then do
                                              _ <- var-write scan-bad True
                                              False
                                            else do
                                              kv <- raw-load-u64 va
                                              cur-sum <- var-read sum-v
                                              _ <- var-write sum-v (wrapping-add-u64 cur-sum kv)
                                              b6 <- raw-load-u8 (wrapping-add-i64 ka 6)
                                              b7 <- raw-load-u8 (wrapping-add-i64 ka 7)
                                              let knum = wrapping-add-u64 (wrapping-mul-u64 (u8-to-u64 (wrapping-sub-u8 b6 48)) 10) (u8-to-u64 (wrapping-sub-u8 b7 48))
                                              pk <- var-read prev-k
                                              case le-u64 knum pk of
                                                True -> do
                                                  _ <- var-write scan-bad True
                                                  False
                                                False -> do
                                                  _ <- var-write prev-k knum
                                                  True)
                                          case var-read scan-bad || ne-u32 scanned 14 || ne-u64 (var-read sum-v) 31147 of
                                            True -> do
                                              _ <- lsm-engine-destroy eng
                                              11
                                            False -> do
                                              -- Phase 5: Bloom negative lookup skip & S3-FIFO page cache hit verification
                                              ok5 <- put-even-keys ops eng kbuf vbuf 100 300 50000
                                              fl5 <- lsm-flush ops eng
                                              skips-before <- lsm-bloom-skips eng
                                              ok-neg <- probe-bloom-negatives ops eng kbuf obuf 100 300
                                              skips-after <- lsm-bloom-skips eng
                                              let skips-delta = wrapping-sub-u64 skips-after skips-before
                                              _warm <- check-present-range ops eng kbuf obuf 0 5 2000
                                              hits-before <- lsm-cache-hits eng
                                              reads-before <- lsm-disk-reads eng
                                              ok-hot <- check-present-range ops eng kbuf obuf 0 5 2000
                                              hits-after <- lsm-cache-hits eng
                                              reads-after <- lsm-disk-reads eng
                                              case not ok5 || ne-u32 fl5 lsm-ok || not ok-neg || lt-u64 skips-delta 150 of
                                                True -> do
                                                  _ <- lsm-engine-destroy eng
                                                  12
                                                False ->
                                                  case not ok-hot || le-u64 hits-after hits-before || ne-u64 reads-after reads-before of
                                                    True -> do
                                                      _ <- lsm-engine-destroy eng
                                                      13
                                                    False -> do
                                                      -- Phase 6: Castagnoli CRC32C tamper detection on SSTable data block!
                                                      vm <- lsm-manifest eng
                                                      t0 <- version-manifest-get-table vm 0
                                                      t0-fd <- sst-file-fd t0
                                                      _d1 <- lsm-engine-destroy eng
                                                      case sim-disk-pread w t0-fd 0 4096 of
                                                        Err _ -> 14
                                                        Ok blk-bytes ->
                                                          if 42 < bytes-len blk-bytes then do
                                                            let orig = bytes-get-u8 blk-bytes 42
                                                            let _flip = bytes-set-u8 blk-bytes 42 (bit-xor-u8 orig 1)
                                                            _pw <- sim-disk-pwrite w t0-fd 0 blk-bytes
                                                            _fs <- sim-disk-fsync w t0-fd
                                                            case lsm-engine-new wal-fd man-fd cfg of
                                                              None -> 15
                                                              Some eng2 -> do
                                                                rec <- lsm-recover ops eng2
                                                                case ne-u32 rec.lrr-status lsm-ok of
                                                                  True -> do
                                                                    _ <- lsm-engine-destroy eng2
                                                                    16
                                                                  False -> do
                                                                    -- Key 0 lives in L2 SSTable page 0 (now tampered!)
                                                                    _k0 <- write-key kbuf 0
                                                                    r-corrupt <- lsm-get-raw ops eng2 kbuf 8 obuf 64
                                                                    _d2 <- lsm-engine-destroy eng2
                                                                    if ne-u32 r-corrupt.lg-status lsm-status-corrupt then 17
                                                                      else 0
                                                          else 18

main: forall (r: Region). [IO, IO r, MVar, Mut r] Int
main = do
  s-u64 <- engine-dma-alloc 4096 4096
  if eq-u64 s-u64 0 then 99
    else do
      rc <- run-lifecycle (wrapping-u64-to-i64 s-u64)
      _f <- engine-dma-free s-u64 4096
      int-from-i64 (u32-to-i64 rc)
"#;

    build_and_run_leak_checked("full-lifecycle-compaction-tamper", src, 0);
}

// =========================================================================
// 3. 5,000-Seed Deterministic Crash + Compaction Chaos Suite
// =========================================================================

#[test]
fn store_lsm_5000_seed_crash_and_compaction_chaos() {
    let src = r#"
import data/bool
import data/bytes
import data/machine
import data/nat
import data/option
import data/string
import data/mutable/hash-table
import data/mutable/var
import engine/sim
import engine/sim/faults
import engine/types
import prim/atomic
import store/lsm/compaction
import store/lsm/engine
import text/show

foreign import ccall "write" c-write: I32 -> I64 -> I64 -> [IO] I64

write-str: String -> [IO] Unit
write-str s = do
  let b = string-to-bytes s
  _ <- c-write 1 (bytes-data b) (nat-to-i64 (bytes-len b))
  let _ = bytes-len b
  ()

-- 16-key reference linear KV model stored in DMA scratch (0 allocs):
--   ref-pres[0..15] at scratch + 256 (`U32` 0/1 per key)
--   ref-vals[0..15] at scratch + 384 (`U64` value per key)
#[inline(always)]
#[no-alloc]
write-chaos-key: I64 -> U32 -> [MVar] Unit
write-chaos-key buf idx = do
  let d1 = div-u32 idx 10
  let d0 = rem-u32 idx 10
  _0 <- raw-store-u32 buf 0x5F79656B
  _1 <- raw-store-u8 (wrapping-add-i64 buf 4) 48
  _2 <- raw-store-u8 (wrapping-add-i64 buf 5) 48
  _3 <- raw-store-u8 (wrapping-add-i64 buf 6) (wrapping-add-u8 48 (wrapping-u32-to-u8 d1))
  raw-store-u8 (wrapping-add-i64 buf 7) (wrapping-add-u8 48 (wrapping-u32-to-u8 d0))

#[no-alloc]
clear-ref-model: I64 -> U32 -> [MVar] Unit
clear-ref-model sc i =
  if ge-u32 i 16 then ()
  else do
    _0 <- raw-store-u32 (wrapping-add-i64 (wrapping-add-i64 sc 256) (wrapping-shl-i64 (u32-to-i64 i) 2)) 0
    _1 <- raw-store-u64 (wrapping-add-i64 (wrapping-add-i64 sc 384) (wrapping-shl-i64 (u32-to-i64 i) 3)) 0
    clear-ref-model sc (wrapping-add-u32 i 1)

#[inline(always)]
#[no-alloc]
ref-set: I64 -> U32 -> U64 -> [MVar] Unit
ref-set sc k v = do
  _0 <- raw-store-u32 (wrapping-add-i64 (wrapping-add-i64 sc 256) (wrapping-shl-i64 (u32-to-i64 k) 2)) 1
  raw-store-u64 (wrapping-add-i64 (wrapping-add-i64 sc 384) (wrapping-shl-i64 (u32-to-i64 k) 3)) v

#[inline(always)]
#[no-alloc]
ref-del: I64 -> U32 -> [MVar] Unit
ref-del sc k =
  raw-store-u32 (wrapping-add-i64 (wrapping-add-i64 sc 256) (wrapping-shl-i64 (u32-to-i64 k) 2)) 0

#[inline(always)]
#[no-alloc]
ref-is-live: I64 -> U32 -> [MVar] Bool
ref-is-live sc k =
  ne-u32 (raw-load-u32 (wrapping-add-i64 (wrapping-add-i64 sc 256) (wrapping-shl-i64 (u32-to-i64 k) 2))) 0

#[inline(always)]
#[no-alloc]
ref-val: I64 -> U32 -> [MVar] U64
ref-val sc k =
  raw-load-u64 (wrapping-add-i64 (wrapping-add-i64 sc 384) (wrapping-shl-i64 (u32-to-i64 k) 3))

#[no-alloc]
ref-live-count: I64 -> U32 -> U32 -> [MVar] U32
ref-live-count sc i acc =
  if ge-u32 i 16 then acc
  else do
    live <- ref-is-live sc i
    let next = if live then wrapping-add-u32 acc 1 else acc
    ref-live-count sc (wrapping-add-u32 i 1) next

-- Crash all virtual SSTable disks in `sst-map` for ids `1..max-id`.
crash-sst-disks: forall (r: Region). SimWorld r -> HashTable r Nat I32 -> U32 -> U32 -> [Mut r] Unit
crash-sst-disks w sst-map fid limit =
  if ge-u32 fid limit then ()
  else do
    _ <- case hash-table-lookup sst-map (u32-to-nat fid) of
      Some raw -> do
        _c <- sim-disk-crash-power-loss! w (fd-of raw)
        ()
      None -> ()
    crash-sst-disks w sst-map (wrapping-add-u32 fid 1) limit

-- Verify 100% point-lookup equality across all 16 keys against the reference linear model.
verify-all-keys: forall (r: Region). LsmStorageOps r -> LsmEngine -> I64 -> U32 -> [IO, IO r, MVar, Mut r] U32
verify-all-keys ops eng sc k =
  if ge-u32 k 16 then 0
  else do
    let kbuf = sc
    let obuf = wrapping-add-i64 sc 128
    _wk <- write-chaos-key kbuf k
    r <- lsm-get-raw ops eng kbuf 8 obuf 64
    if ref-is-live sc k then
      if ne-u32 r.lg-status lsm-status-found then 30
        else if ne-u32 r.lg-val-len 8 then 31
        else if ne-u64 (raw-load-u64 obuf) (ref-val sc k) then 32
        else verify-all-keys ops eng sc (wrapping-add-u32 k 1)
      else
        if ne-u32 r.lg-status lsm-status-not-found then 33
          else verify-all-keys ops eng sc (wrapping-add-u32 k 1)

-- Verify full range scan matches the reference linear model (exact live count + values + order).
verify-range-scan: forall (r: Region). LsmStorageOps r -> LsmEngine -> I64 -> [IO, IO r, MVar, Mut r] U32
verify-range-scan ops eng sc = do
  bad <- var-new False
  last-k <- var-new (-1: I32)
  emitted <- lsm-range-scan-raw ops eng 0 0 0 0 (\ka kl va vl _sq ->
    if ne-u32 kl 8 || ne-u32 vl 8 then do
      _ <- var-write bad True
      False
    else do
      b6 <- raw-load-u8 (wrapping-add-i64 ka 6)
      b7 <- raw-load-u8 (wrapping-add-i64 ka 7)
      let d1 = u8-to-u32 (wrapping-sub-u8 b6 48)
      let d0 = u8-to-u32 (wrapping-sub-u8 b7 48)
      let k = wrapping-add-u32 (wrapping-mul-u32 d1 10) d0
      let ki = wrapping-u32-to-i32 k
      lk <- var-read last-k
      case ge-u32 k 16 || le-i32 ki lk of
        True -> do
          _ <- var-write bad True
          False
        False ->
          case not (ref-is-live sc k) || ne-u64 (raw-load-u64 va) (ref-val sc k) of
            True -> do
              _ <- var-write bad True
              False
            False -> do
              _ <- var-write last-k ki
              True)
  if var-read bad then 35
    else if ne-u32 emitted (ref-live-count sc 0 0) then 36
    else 0

-- Execute `steps` randomized operations on seed `seed-id`:
--   0..4  : put / overwrite
--   5..6  : delete
--   7     : flush MemTable -> L0 SSTable + manifest sync
--   8     : leveled compaction (L0->L1 or L1->L2) + manifest sync
--   9     : clean power-loss crash (drop MemTable/cache) + lsm-recover
--   10..11: torn uncommitted WAL tail + power-loss crash (100% torn sector) + lsm-recover
chaos-step-loop: forall (r: Region).
     SimWorld r
  -> HashTable r Nat I32
  -> LsmStorageOps r
  -> Fd
  -> Fd
  -> LsmConfig
  -> LsmEngine
  -> I64
  -> U32
  -> U32
  -> U64
  -> [IO, IO r, MVar, Mut r] U32
chaos-step-loop w sst-map ops wal-fd man-fd cfg eng sc step limit seed-val =
  if ge-u32 step limit then do
    rc1 <- verify-all-keys ops eng sc 0
    rc2 <- if eq-u32 rc1 0 then verify-range-scan ops eng sc
      else rc1
    _d <- lsm-engine-destroy eng
    rc2
  else do
    r0 <- sim-world-next-u64 w
    let op = wrapping-u64-to-u32 (rem-u64 r0 12)
    let k = wrapping-u64-to-u32 (bit-and-u64 (wrapping-shr-u64 r0 8) 15)
    let val = bit-xor-u64 (wrapping-mul-u64 (wrapping-add-u64 seed-val (u32-to-u64 step)) 0x9E3779B97F4A7C15) (u32-to-u64 k)
    let kbuf = sc
    let vbuf = wrapping-add-i64 sc 64
    _wk <- write-chaos-key kbuf k
    _wv <- raw-store-u64 vbuf val
    if lt-u32 op 5 then do
        rc <- lsm-put-raw ops eng kbuf 8 vbuf 8
        case ne-u32 rc lsm-ok of
          True -> do
            _d <- lsm-engine-destroy eng
            10
          False -> do
            _rm <- ref-set sc k val
            chaos-step-loop w sst-map ops wal-fd man-fd cfg eng sc (wrapping-add-u32 step 1) limit seed-val
      else if lt-u32 op 7 then do
        rc <- lsm-delete-raw ops eng kbuf 8
        case ne-u32 rc lsm-ok of
          True -> do
            _d <- lsm-engine-destroy eng
            11
          False -> do
            _rm <- ref-del sc k
            chaos-step-loop w sst-map ops wal-fd man-fd cfg eng sc (wrapping-add-u32 step 1) limit seed-val
      else if eq-u32 op 7 then do
        rc <- lsm-flush ops eng
        case ne-u32 rc lsm-ok of
          True -> do
            _d <- lsm-engine-destroy eng
            12
          False ->
            chaos-step-loop w sst-map ops wal-fd man-fd cfg eng sc (wrapping-add-u32 step 1) limit seed-val
      else if eq-u32 op 8 then do
        res <- lsm-compact ops eng
        case ne-u32 res.cres-status compact-ok && ne-u32 res.cres-status compact-err-empty of
          True -> do
            _d <- lsm-engine-destroy eng
            13
          False ->
            chaos-step-loop w sst-map ops wal-fd man-fd cfg eng sc (wrapping-add-u32 step 1) limit seed-val
      else do
        -- Crash & Recover!
        _tear <- if eq-u32 op 10 then do
            _wv2 <- raw-store-u64 (wrapping-add-i64 sc 1024) 0xDEADBEEFCAFEBABE
            _wv3 <- raw-store-u64 (wrapping-add-i64 sc 3200) 0xFEEDFACE12345678
            _st <- lsm-stage-unfsynced-put-raw ops eng kbuf 8 (wrapping-add-i64 sc 1024) 2500
            _sf <- sim-world-set-faults w (SimFaultConfig 0 0 0 0 0 0 0 0 0 1000000 0 0)
            ()
          else if eq-u32 op 11 then do
            _sf <- sim-world-set-faults w (SimFaultConfig 0 0 0 0 0 0 0 0 0 0 1000000 0)
            _st <- lsm-stage-unfsynced-delete-raw ops eng kbuf 8
            _fs <- sim-disk-fsync w wal-fd
            _sf2 <- sim-world-set-faults w faults-clean
            ()
          else
            sim-world-set-faults w faults-clean
        vm <- lsm-manifest eng
        max-fid <- version-manifest-next-file-id vm
        _cw <- sim-disk-crash-power-loss! w wal-fd
        _cm <- sim-disk-crash-power-loss! w man-fd
        _cs <- crash-sst-disks w sst-map 1 max-fid
        _clr-f <- sim-world-set-faults w faults-clean
        _d <- lsm-engine-destroy eng
        -- Reopen a brand-new LsmEngine (empty volatile MemTables & S3-FIFO cache) and recover!
        case lsm-engine-new wal-fd man-fd cfg of
          None -> 14
          Some eng2 -> do
            rep <- lsm-recover ops eng2
            case ne-u32 rep.lrr-status lsm-ok of
              True -> do
                _d2 <- lsm-engine-destroy eng2
                15
              False -> do
                vrc <- verify-all-keys ops eng2 sc 0
                case ne-u32 vrc 0 of
                  True -> do
                    _d2 <- lsm-engine-destroy eng2
                    vrc
                  False ->
                    chaos-step-loop w sst-map ops wal-fd man-fd cfg eng2 sc (wrapping-add-u32 step 1) limit seed-val

run-one-seed: forall (r: Region). I64 -> U32 -> [IO, IO r, MVar, Mut r] U32
run-one-seed sc seed-idx = do
  let seed-val = wrapping-add-u64 (u32-to-u64 seed-idx) 0x6C736D5F6368616F
  _cl <- clear-ref-model sc 0
  w <- sim-world-new seed-val faults-clean
  wal-fd <- sim-disk-open w 4096 1024
  man-fd <- sim-disk-open w 4096 8
  sst-map <- hash-table-new ()
  ops <- lsm-sim-storage-ops w 4096 256 sst-map
  let cfg = LsmConfig 16384 6144 16 2 2 16 131072 8192 1
  case lsm-engine-new wal-fd man-fd cfg of
    None -> 20
    Some eng -> do
      e-init <- lsm-engine-init ops eng
      case io-error-is-ok e-init of
        False -> do
          _d <- lsm-engine-destroy eng
          21
        True ->
          chaos-step-loop w sst-map ops wal-fd man-fd cfg eng sc 0 18 seed-val

run-all-seeds: forall (r: Region). I64 -> U32 -> U32 -> [IO, IO r, MVar, Mut r] U32
run-all-seeds sc cur total =
  if ge-u32 cur total then 0
  else do
    rc <- run-one-seed sc cur
    case ne-u32 rc 0 of
      True -> do
        _p1 <- write-str "FAIL_SEED="
        _p2 <- write-str (show (u32-to-nat cur))
        _p3 <- write-str " RC="
        _p4 <- write-str (show (u32-to-nat rc))
        _p5 <- write-str "\n"
        rc
      False -> run-all-seeds sc (wrapping-add-u32 cur 1) total

main: forall (r: Region). [IO, IO r, MVar, Mut r] Int
main = do
  sc-u64 <- engine-dma-alloc 8192 4096
  if eq-u64 sc-u64 0 then 99
    else do
      let sc = wrapping-u64-to-i64 sc-u64
      rc <- run-all-seeds sc 0 5000
      _f <- engine-dma-free sc-u64 8192
      _p <- if eq-u32 rc 0 then write-str "CHAOS_SEEDS_PASSED=5000\n"
        else ()
      int-from-i64 (u32-to-i64 rc)
"#;

    let t0 = Instant::now();
    let (stdout, _stderr) = build_and_run_leak_checked("chaos-5000-seeds", src, 0);
    let elapsed = t0.elapsed();
    assert!(
        stdout.contains("CHAOS_SEEDS_PASSED=5000"),
        "expected CHAOS_SEEDS_PASSED=5000 in stdout:\n{stdout}"
    );
    eprintln!(
        "[Store.Lsm.Engine 5,000-seed crash+compaction chaos] 5,000/5,000 seeds passed (incl. compile+run): {:.2}s, leaked=0",
        elapsed.as_secs_f64()
    );
}

// =========================================================================
// 4. Live macOS F_NOCACHE persistence + reopen recovery + 50,000 steady-state
//    point lookups (p99 < 250 us, allocs == 0, atomic_rc == 0, leaked == 0)
// =========================================================================

#[cfg(target_os = "macos")]
#[test]
fn store_lsm_darwin_f_nocache_persistence_and_50k_zero_alloc_lookups() {
    let tmp_dir = fresh_dir("darwin-live-lsm");
    let wal_path = tmp_dir.join("lsm.wal");
    let man_path = tmp_dir.join("lsm.manifest");
    let dir_escaped = tmp_dir
        .to_string_lossy()
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    let wal_escaped = wal_path
        .to_string_lossy()
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    let man_escaped = man_path
        .to_string_lossy()
        .replace('\\', "\\\\")
        .replace('"', "\\\"");

    let src = r#"
import data/bool
import data/bytes
import data/machine
import data/nat
import data/option
import data/result
import data/string
import engine/reactor/darwin
import engine/types
import prim/atomic
import prim/sys/io/darwin
import store/lsm/bloom
import store/lsm/buffer-pool
import store/lsm/mem-table
import store/lsm/compaction
import store/lsm/engine
import text/show

foreign import ccall "write" c-write: I32 -> I64 -> I64 -> [IO] I64

write-str: String -> [IO] Unit
write-str s = do
  let b = string-to-bytes s
  _ <- c-write 1 (bytes-data b) (nat-to-i64 (bytes-len b))
  let _ = bytes-len b
  ()

write-kv: String -> U64 -> [IO] Unit
write-kv prefix v = do
  _0 <- write-str prefix
  _1 <- write-str (show (nat-from-i64 (mask-i64 (wrapping-u64-to-i64 v) 9223372036854775807)))
  write-str "\n"

#[inline(always)]
#[no-alloc]
write-live-key: I64 -> U32 -> [MVar] Unit
write-live-key buf idx = do
  let d3 = div-u32 idx 1000
  let r3 = rem-u32 idx 1000
  let d2 = div-u32 r3 100
  let r2 = rem-u32 r3 100
  let d1 = div-u32 r2 10
  let d0 = rem-u32 r2 10
  _0 <- raw-store-u32 buf 0x6D736C6B
  _1 <- raw-store-u8 (wrapping-add-i64 buf 4) (wrapping-add-u8 48 (wrapping-u32-to-u8 d3))
  _2 <- raw-store-u8 (wrapping-add-i64 buf 5) (wrapping-add-u8 48 (wrapping-u32-to-u8 d2))
  _3 <- raw-store-u8 (wrapping-add-i64 buf 6) (wrapping-add-u8 48 (wrapping-u32-to-u8 d1))
  raw-store-u8 (wrapping-add-i64 buf 7) (wrapping-add-u8 48 (wrapping-u32-to-u8 d0))

put-batch: forall (r: Region). LsmStorageOps r -> LsmEngine -> I64 -> I64 -> U32 -> U32 -> U64 -> [IO, IO r, MVar, Mut r] Bool
put-batch ops eng kbuf vbuf i end base =
  if ge-u32 i end then True
  else do
    _k <- write-live-key kbuf i
    _v <- raw-store-u64 vbuf (wrapping-add-u64 base (u32-to-u64 i))
    rc <- lsm-put-raw ops eng kbuf 8 vbuf 8
    if ne-u32 rc lsm-ok then False
      else put-batch ops eng kbuf vbuf (wrapping-add-u32 i 1) end base

del-batch: forall (r: Region). LsmStorageOps r -> LsmEngine -> I64 -> U32 -> U32 -> [IO, IO r, MVar, Mut r] Bool
del-batch ops eng kbuf i end =
  if ge-u32 i end then True
  else do
    _k <- write-live-key kbuf i
    rc <- lsm-delete-raw ops eng kbuf 8
    if ne-u32 rc lsm-ok then False
      else del-batch ops eng kbuf (wrapping-add-u32 i 1) end

verify-live-range: forall (r: Region). LsmStorageOps r -> LsmEngine -> I64 -> I64 -> U32 -> U32 -> U64 -> [IO, IO r, MVar, Mut r] Bool
verify-live-range ops eng kbuf obuf i end base =
  if ge-u32 i end then True
  else do
    _k <- write-live-key kbuf i
    r <- lsm-get-raw ops eng kbuf 8 obuf 64
    if ne-u32 r.lg-status lsm-status-found || ne-u32 r.lg-val-len 8 then False
      else if ne-u64 (raw-load-u64 obuf) (wrapping-add-u64 base (u32-to-u64 i)) then False
      else verify-live-range ops eng kbuf obuf (wrapping-add-u32 i 1) end base

verify-del-range: forall (r: Region). LsmStorageOps r -> LsmEngine -> I64 -> I64 -> U32 -> U32 -> [IO, IO r, MVar, Mut r] Bool
verify-del-range ops eng kbuf obuf i end =
  if ge-u32 i end then True
  else do
    _k <- write-live-key kbuf i
    r <- lsm-get-raw ops eng kbuf 8 obuf 64
    if ne-u32 r.lg-status lsm-status-not-found then False
      else verify-del-range ops eng kbuf obuf (wrapping-add-u32 i 1) end

-- 50,000 steady-state point lookups
hot-lookup50k: LsmEngine -> I64 -> I64 -> I64 -> U32 -> U32 -> U32 -> [IO, MVar] U32
hot-lookup50k eng kbuf obuf hist i limit ok-acc =
  if ge-u32 i limit then ok-acc
  else do
    let sel = rem-u32 i 250
    let k = if lt-u32 sel 200 then sel else wrapping-add-u32 sel 300
    _wk <- write-live-key kbuf k
    t0 <- darwin-clock-monotonic-ns ()
    res <- lsm-get-cached-raw eng kbuf 8 obuf 64
    t1 <- darwin-clock-monotonic-ns ()
    let dt-ns = saturating-sub-u64 t1 t0
    let dt-us = div-u64 dt-ns 1000
    let bkt = if gt-u64 dt-us 511 then (511: U32) else wrapping-u64-to-u32 dt-us
    let bp = wrapping-add-i64 hist (wrapping-shl-i64 (u32-to-i64 bkt) 2)
    old-cnt <- raw-load-u32 bp
    _hb <- raw-store-u32 bp (wrapping-add-u32 old-cnt 1)
    good <- if lt-u32 k 100 then
        if eq-u32 res.lg-status lsm-status-found then eq-u64 (raw-load-u64 obuf) (wrapping-add-u64 10000 (u32-to-u64 k)) else eq-u32 0 1
      else if lt-u32 k 120 then
        eq-u32 res.lg-status lsm-status-not-found
      else if lt-u32 k 200 then
        if eq-u32 res.lg-status lsm-status-found then eq-u64 (raw-load-u64 obuf) (wrapping-add-u64 20000 (u32-to-u64 k)) else eq-u32 0 1
      else
        eq-u32 res.lg-status lsm-status-not-found
    let next-ok = if good then wrapping-add-u32 ok-acc 1 else ok-acc
    hot-lookup50k eng kbuf obuf hist (wrapping-add-u32 i 1) limit next-ok

-- Compute percentile bucket (in microseconds) from 512-bucket histogram.
hist-percentile: I64 -> U32 -> U32 -> U32 -> [MVar] U32
hist-percentile hist i cum goal =
  if ge-u32 i 512 then 511
  else do
    c <- raw-load-u32 (wrapping-add-i64 hist (wrapping-shl-i64 (u32-to-i64 i) 2))
    let next = wrapping-add-u32 cum c
    if ge-u32 next goal then i
      else hist-percentile hist (wrapping-add-u32 i 1) next goal

run-live-darwin: forall (r: Region). I64 -> [IO, IO r, MVar, Mut r] U32
run-live-darwin sc = do
  let kbuf = sc
  let vbuf = wrapping-add-i64 sc 64
  let obuf = wrapping-add-i64 sc 128
  let hist = wrapping-add-i64 sc 4096
  let dir-path = string-to-bytes "__LSM_DIR__"
  let wal-path = string-to-bytes "__WAL_PATH__"
  let man-path = string-to-bytes "__MAN_PATH__"
  let create-flags = wrapping-i64-to-i32 (bit-or-i64 (bit-or-i64 o-rdwr o-creat) o-trunc)
  let reopen-flags = wrapping-i64-to-i32 o-rdwr
  ops <- lsm-darwin-storage-ops dir-path
  let cfg = LsmConfig 65536 56000 64 4 4 64 4194304 16384 1
  case (darwin-open-direct wal-path create-flags, darwin-open-direct man-path create-flags) of
    (Ok wfd1, Ok mfd1) ->
      case lsm-engine-new wfd1 mfd1 cfg of
        None -> do
          _0 <- darwin-close-fd wfd1
          _1 <- darwin-close-fd mfd1
          1
        Some eng1 -> do
          e-init <- lsm-engine-init ops eng1
          -- Batch 1: keys 0..119 (base 10000) -> flush -> compact L0->L1 -> compact L1->L2
          ok1 <- put-batch ops eng1 kbuf vbuf 0 120 10000
          fl1 <- lsm-flush ops eng1
          c1 <- lsm-compact ops eng1
          c2 <- lsm-compact ops eng1
          -- Batch 2: delete 100..119, put 120..149 (base 20000) -> flush to L0 -> compact L0->L1
          ok2 <- del-batch ops eng1 kbuf 100 120 && put-batch ops eng1 kbuf vbuf 120 150 20000
          fl2 <- lsm-flush ops eng1
          c3 <- lsm-compact ops eng1
          -- Batch 3: put 150..199 (base 20000) left in WAL + Active MemTable (unflushed!)
          ok3 <- put-batch ops eng1 kbuf vbuf 150 200 20000
          _d1 <- lsm-engine-destroy-with ops eng1
          _cw1 <- darwin-close-fd wfd1
          _cm1 <- darwin-close-fd mfd1
          if not (io-error-is-ok e-init) || not ok1 || ne-u32 fl1 lsm-ok || ne-u32 c1.cres-status compact-ok || ne-u32 c2.cres-status compact-ok then 2
            else if not ok2 || ne-u32 fl2 lsm-ok || ne-u32 c3.cres-status compact-ok || not ok3 then 3
            else
              -- Reopen completely fresh F_NOCACHE fds and recover!
              case (darwin-open-direct wal-path reopen-flags, darwin-open-direct man-path reopen-flags) of
                (Ok wfd2, Ok mfd2) ->
                  case lsm-engine-new wfd2 mfd2 cfg of
                    None -> do
                      _0 <- darwin-close-fd wfd2
                      _1 <- darwin-close-fd mfd2
                      4
                    Some eng2 -> do
                      rep <- lsm-recover ops eng2
                      case ne-u32 rep.lrr-status lsm-ok || ne-u64 rep.lrr-wal-replayed 50 of
                        True -> do
                          _d2 <- lsm-engine-destroy-with ops eng2
                          _cw2 <- darwin-close-fd wfd2
                          _cm2 <- darwin-close-fd mfd2
                          5
                        False -> do
                          -- Verify every live and deleted key (also warms S3-FIFO cache for all SSTable pages!)
                          v-ok <- verify-live-range ops eng2 kbuf obuf 0 100 10000 && verify-del-range ops eng2 kbuf obuf 100 120 && verify-live-range ops eng2 kbuf obuf 120 200 20000
                          case not v-ok of
                            True -> do
                              _d2 <- lsm-engine-destroy-with ops eng2
                              _cw2 <- darwin-close-fd wfd2
                              _cm2 <- darwin-close-fd mfd2
                              6
                            False -> do
                              -- Steady-state 50,000 point-lookup benchmark:
                              -- assert p99 < 250 us, allocs == 0, atomic_rc == 0!
                              _rst <- engine-thread-counters-reset ()
                              ok-cnt <- hot-lookup50k eng2 kbuf obuf hist 0 50000 0
                              allocs <- engine-thread-alloc-count ()
                              atomic-rcs <- engine-thread-atomic-rc-count ()
                              p50-us <- hist-percentile hist 0 0 25000
                              p99-us <- hist-percentile hist 0 0 49500
                              _p0 <- write-kv "LOOKUP_OK=" (u32-to-u64 ok-cnt)
                              _p1 <- write-kv "P50_US=" (u32-to-u64 p50-us)
                              _p2 <- write-kv "P99_US=" (u32-to-u64 p99-us)
                              _p3 <- write-kv "ALLOCS=" allocs
                              _p4 <- write-kv "ATOMIC_RC=" atomic-rcs
                              _d2 <- lsm-engine-destroy-with ops eng2
                              _cw2 <- darwin-close-fd wfd2
                              _cm2 <- darwin-close-fd mfd2
                              if ne-u32 ok-cnt 50000 then 10
                                else if ne-u64 allocs 0 then 11
                                else if ne-u64 atomic-rcs 0 then 12
                                else if ge-u32 p99-us 250 then 13
                                else 0
                _ -> 14
    _ -> 15

main: forall (r: Region). [IO, IO r, MVar, Mut r] Int
main = do
  sc-u64 <- engine-dma-alloc 8192 4096
  if eq-u64 sc-u64 0 then 99
    else do
      rc <- run-live-darwin (wrapping-u64-to-i64 sc-u64)
      _f <- engine-dma-free sc-u64 8192
      int-from-i64 (u32-to-i64 rc)
"#
    .replace("__LSM_DIR__", &dir_escaped)
    .replace("__WAL_PATH__", &wal_escaped)
    .replace("__MAN_PATH__", &man_escaped);

    let (stdout, _stderr) =
        build_and_run_leak_checked("darwin-f-nocache-and-50k-lookups", &src, 0);
    let _ = std::fs::remove_dir_all(&tmp_dir);

    let parse_metric = |prefix: &str| -> u64 {
        stdout
            .lines()
            .find(|l| l.starts_with(prefix))
            .unwrap_or_else(|| panic!("missing {prefix} in stdout:\n{stdout}"))
            .trim_start_matches(prefix)
            .trim()
            .parse()
            .expect("parse metric")
    };
    let ok = parse_metric("LOOKUP_OK=");
    let p50 = parse_metric("P50_US=");
    let p99 = parse_metric("P99_US=");
    let allocs = parse_metric("ALLOCS=");
    let atomic_rc = parse_metric("ATOMIC_RC=");
    assert_eq!(ok, 50000);
    assert_eq!(allocs, 0);
    assert_eq!(atomic_rc, 0);
    assert!(p99 < 250, "expected p99 < 250 us, got p99={p99} us");
    eprintln!(
        "[Store.Lsm.Engine live macOS F_NOCACHE + 50k lookups] ok={ok}/50000 p50={p50}us p99={p99}us allocs={allocs} atomic_rc={atomic_rc} leaked=0"
    );
}
