//! Integration, POD ABI layout, `#[no-alloc]` verification, RESP2/RESP3
//! conformance & DoS corpus, 1,000-trial `Effect.Test.Property` differential
//! round-trip & split-boundary fuzzing, and 100,000-command steady-state
//! pipelined zero-allocation hot-loop tests for `Store.Kv.Resp`.
//!
//! Routed through `common::drive_with_profile_opts` so the exact same suite
//! runs against both the Rust seed and the Stage 3 self-hosted compiler.

mod common;

use cinch::check::StageMode;
use cinch::core::TargetProfile;
use cinch::driver::{DriverOptions, Mode, Package};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

const STDLIB_PKG: &str = include_str!("../../packages/stdlib/package.toml");

fn fresh_dir(tag: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "cinch-store-kv-resp-{tag}-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn build_and_run_leak_checked(tag: &str, src: &str, expected_code: i32) -> (String, String) {
    let dir = fresh_dir(tag);
    std::fs::write(dir.join("Main.cinch"), src).expect("write Main.cinch");
    let exe = dir.join(format!("resp-{tag}"));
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
// 1. Manifest registration, POD ABI layout, and #[no-alloc] interface check
// =========================================================================

#[test]
fn store_kv_resp_manifest_pod_abi_and_no_alloc_check() {
    let pkg = Package::parse(STDLIB_PKG).expect("parse packages/stdlib/package.toml");
    let entry = pkg
        .modules
        .iter()
        .find(|m| m.name == "Store.Kv.Resp")
        .expect("Store.Kv.Resp missing from packages/stdlib/package.toml modules");
    assert_eq!(entry.path, "Store/Kv/Resp.cinch");

    // Compile-time #[no-alloc] audit + runtime POD ABI & enum round-trip check
    let src = r##"
import data/bool
import data/machine
import engine/types
import prim/atomic
import store/kv/resp

#[no-alloc]
audit-no-alloc-hot-path: I64 -> I64 -> I64 -> I64 -> I64 -> [MVar] U32
audit-no-alloc-hot-path rx-base cmds-out args-out tx-base enc-addr = do
  _e0 <- resp-cmd-view-empty ()
  _e1 <- resp-batch-empty ()
  _e2 <- resp-value-empty ()
  cv <- resp-parse-command rx-base 0 32 1 args-out 0 16
  br <- resp-extract-pipeline-batch rx-base 0 64 1 cmds-out 16 args-out 64 16
  rv <- resp-parse-value rx-base 0 32 1
  _rvh <- resp-parse-value-head rx-base 0 32 1
  let _sp0 = resp-value-span rv
  let _sp1 = resp-value-verbatim-enc-span rv
  _cm <- resp-match-cmd-dma rx-base 0 3
  _sa <- resp-store-arg args-out 0 (byte-span-make 1 2 3 0)
  _la <- resp-load-arg args-out 0
  _sc <- resp-store-cmd cmds-out 0 cv
  _lc <- resp-load-cmd cmds-out 0
  p0 <- resp-write-ok tx-base 0 512
  p1 <- resp-write-pong tx-base p0 512
  p2 <- resp-write-null-v2 tx-base p1 512
  p3 <- resp-write-null-v3 tx-base p2 512
  p4 <- resp-write-zero tx-base p3 512
  p5 <- resp-write-one tx-base p4 512
  p6 <- resp-write-null-array tx-base p5 512
  p7 <- resp-write-simple-str tx-base p6 512 enc-addr 3
  p8 <- resp-write-error tx-base p7 512 enc-addr 3
  p9 <- resp-write-int tx-base p8 512 (-42)
  p10 <- resp-write-bool tx-base p9 512 (eq-u32 0 0)
  p11 <- resp-write-bulk-raw tx-base p10 512 enc-addr 3
  p12 <- resp-write-bulk-error tx-base p11 512 enc-addr 3
  p13 <- resp-write-verbatim tx-base p12 512 enc-addr enc-addr 3
  p14 <- resp-write-double-raw tx-base p13 512 enc-addr 3
  p15 <- resp-write-bignum-raw tx-base p14 512 enc-addr 3
  p16 <- resp-write-array-header tx-base p15 512 2
  p17 <- resp-write-map-header tx-base p16 512 1
  p18 <- resp-write-set-header tx-base p17 512 1
  p19 <- resp-write-push-header tx-base p18 512 1
  wrapping-add-u32 br.rb-bytes-consumed p19

check-status-rt: U8 -> Bool
check-status-rt c =
  if gt-u8 c 17 then True
  else
    let st = resp-status-from-u8 c in
    if eq-u8 (resp-status-to-u8 st) c && resp-status-eq st st then
      check-status-rt (wrapping-add-u8 c 1)
    else False

check-kind-rt: U8 -> Bool
check-kind-rt c =
  if gt-u8 c 15 then True
  else
    let k = resp-val-kind-from-u8 c in
    if eq-u8 (resp-val-kind-to-u8 k) c && resp-val-kind-eq k k then
      check-kind-rt (wrapping-add-u8 c 1)
    else False

check-cmd-rt: U8 -> Bool
check-cmd-rt c =
  if gt-u8 c 15 then True
  else
    let k = resp-cmd-kind-from-u8 c in
    if eq-u8 (resp-cmd-kind-to-u8 k) c && resp-cmd-kind-eq k k then
      check-cmd-rt (wrapping-add-u8 c 1)
    else False

main: [IO, MVar] Int
main = do
  dma <- engine-dma-alloc 8192 4096
  if eq-u64 dma 0 then 99
    else do
      let base = wrapping-u64-to-i64 dma
      let cmds = wrapping-add-i64 base 1024
      let args = wrapping-add-i64 base 2048
      let tx = wrapping-add-i64 base 3072
      let enc = wrapping-add-i64 base 4096
      _0 <- raw-store-u8 enc 116
      _1 <- raw-store-u8 (wrapping-add-i64 enc 1) 120
      _2 <- raw-store-u8 (wrapping-add-i64 enc 2) 116
      _run <- audit-no-alloc-hot-path base cmds args tx enc

      -- Verify DMA POD slot round-trips and non-overlapping strides
      _sa0 <- resp-store-arg args 0 (byte-span-make 11 22 33 44)
      _sa1 <- resp-store-arg args 1 (byte-span-make 55 66 77 88)
      la0 <- resp-load-arg args 0
      la1 <- resp-load-arg args 1
      let ok-arg = eq-u32 resp-arg-stride 16 && byte-span-eq la0 (byte-span-make 11 22 33 44) && byte-span-eq la1 (byte-span-make 55 66 77 88)

      let cv0 = RespCmdView resp-ok cmd-set 0 0 3 0 25 7 0
      let cv1 = RespCmdView resp-ok cmd-get 1 0 2 3 12 7 0
      _sc0 <- resp-store-cmd cmds 0 cv0
      _sc1 <- resp-store-cmd cmds 1 cv1
      lc0 <- resp-load-cmd cmds 0
      lc1 <- resp-load-cmd cmds 1
      let ok-cmd-slot = (
        eq-u32 resp-cmd-stride 24
          && eq-u8 lc0.rc-status resp-ok && eq-u8 lc0.rc-cmd cmd-set && eq-u8 lc0.rc-is-inline 0
          && eq-u32 lc0.rc-argc 3 && eq-u32 lc0.rc-arg-offset 0 && eq-u32 lc0.rc-consumed 25 && eq-u32 lc0.rc-buf-id 7
          && eq-u8 lc1.rc-status resp-ok && eq-u8 lc1.rc-cmd cmd-get && eq-u8 lc1.rc-is-inline 1
          && eq-u32 lc1.rc-argc 2 && eq-u32 lc1.rc-arg-offset 3 && eq-u32 lc1.rc-consumed 12 && eq-u32 lc1.rc-buf-id 7)

      let ok-enums = (
        check-status-rt 0 && check-kind-rt 0 && check-cmd-rt 0
          && resp-status-is-ok resp-ok
          && resp-status-is-need-more resp-need-more
          && resp-status-is-err resp-err-bad-bulk-len
          && not (resp-status-is-err resp-ok)
          && not (resp-status-is-err resp-need-more))

      _ <- engine-dma-free dma 8192
      if not ok-arg then 1
        else if not ok-cmd-slot then 2
        else if not ok-enums then 3
        else 0
"##;
    build_and_run_leak_checked("manifest-pod-no-alloc", src, 0);
}

// =========================================================================
// 2. Complete RESP2 + RESP3 conformance, 16-command pipelining, byte-by-byte
//    partial reassembly, binary-safe bulk strings, and DoS/malformed corpus
// =========================================================================

#[test]
fn resp2_and_resp3_conformance_pipelining_partial_and_dos_corpus() {
    let src = r##"
import data/bool
import data/bytes
import data/machine
import data/nat
import data/string
import engine/types
import prim/atomic
import store/kv/resp

copy-str-to-dma: String -> I64 -> [MVar] U32
copy-str-to-dma s dst = do
  let b = string-to-bytes s
  let n = bytes-len b
  _ <- copy-bytes-to-dma b 0 dst n
  wrapping-i64-to-u32 (nat-to-i64 n)

copy-bytes-to-dma: Bytes -> Nat -> I64 -> Nat -> [MVar] Unit
copy-bytes-to-dma b i dst n =
  if i >= n then ()
  else if i < bytes-len b then do
    _ <- raw-store-u8 (wrapping-add-i64 dst (nat-to-i64 i)) (bytes-get-u8 b i)
    copy-bytes-to-dma b (i + 1) dst n
  else ()

dma-eq-str: I64 -> U32 -> U32 -> String -> [MVar] Bool
dma-eq-str base off len expected =
  let b = string-to-bytes expected in
  if u32-to-nat len /= bytes-len b then False
  else dma-eq-bytes base off b 0 (bytes-len b)

dma-eq-bytes: I64 -> U32 -> Bytes -> Nat -> Nat -> [MVar] Bool
dma-eq-bytes base off b i n =
  if i >= n then True
  else if i < bytes-len b then do
    got <- raw-load-u8 (wrapping-add-i64 base (wrapping-add-i64 (u32-to-i64 off) (nat-to-i64 i)))
    let exp = bytes-get-u8 b i
    if eq-u8 got exp then dma-eq-bytes base off b (i + 1) n
      else False
  else False

check-cmd-match: I64 -> String -> U8 -> [MVar] Bool
check-cmd-match buf s want = do
  n <- copy-str-to-dma s buf
  eq-u8 (resp-match-cmd-dma buf 0 n) want

check-val-need-more-prefixes: I64 -> U32 -> U32 -> [MVar] Bool
check-val-need-more-prefixes buf prefix full-len =
  if ge-u32 prefix full-len then do
    rv <- resp-parse-value buf 0 full-len 3
    eq-u8 rv.rv-status resp-ok && eq-u32 rv.rv-consumed full-len
  else do
    rv <- resp-parse-value buf 0 prefix 3
    if ne-u8 rv.rv-status resp-need-more then False
      else check-val-need-more-prefixes buf (wrapping-add-u32 prefix 1) full-len

check-cmd-need-more-prefixes: I64 -> I64 -> U32 -> U32 -> [MVar] Bool
check-cmd-need-more-prefixes buf args prefix full-len =
  if ge-u32 prefix full-len then do
    cv <- resp-parse-command buf 0 full-len 5 args 0 16
    eq-u8 cv.rc-status resp-ok && eq-u32 cv.rc-consumed full-len
  else do
    cv <- resp-parse-command buf 0 prefix 5 args 0 16
    if ne-u8 cv.rc-status resp-need-more then False
      else check-cmd-need-more-prefixes buf args (wrapping-add-u32 prefix 1) full-len

expect-val-err: I64 -> String -> U8 -> [MVar] Bool
expect-val-err buf wire want = do
  n <- copy-str-to-dma wire buf
  rv <- resp-parse-value buf 0 n 0
  eq-u8 rv.rv-status want

expect-cmd-err: I64 -> I64 -> String -> U32 -> U8 -> [MVar] Bool
expect-cmd-err buf args wire max-a want = do
  n <- copy-str-to-dma wire buf
  cv <- resp-parse-command buf 0 n 0 args 0 max-a
  eq-u8 cv.rc-status want

write-deep-arrays: I64 -> U32 -> U32 -> U32 -> [MVar] U32
write-deep-arrays buf pos i depth =
  if ge-u32 i depth then
    resp-write-ok buf pos 4096
  else do
    p1 <- resp-write-array-header buf pos 4096 1
    write-deep-arrays buf p1 (wrapping-add-u32 i 1) depth

-- Build a 16-command redis-benchmark -P 16 pipeline batch in DMA
build-pipe16: I64 -> U32 -> U32 -> U32 -> [MVar] U32
build-pipe16 buf pos i total =
  if ge-u32 i total then pos
  else do
    let wire = if eq-u32 (rem-u32 i 2) 0 then "*3\r\n$3\r\nSET\r\n$4\r\nkey0\r\n$5\r\nval00\r\n" else "*2\r\n$3\r\nGET\r\n$4\r\nkey0\r\n"
    n <- copy-str-to-dma wire (wrapping-add-i64 buf (u32-to-i64 pos))
    build-pipe16 buf (wrapping-add-u32 pos n) (wrapping-add-u32 i 1) total

verify-pipe16: I64 -> I64 -> I64 -> U32 -> U32 -> [MVar] Bool
verify-pipe16 buf cmds args i total =
  if ge-u32 i total then True
  else do
    cv <- resp-load-cmd cmds i
    a0 <- resp-load-arg args cv.rc-arg-offset
    a1 <- resp-load-arg args (wrapping-add-u32 cv.rc-arg-offset 1)
    ok-one <- case eq-u32 (rem-u32 i 2) 0 of
      True -> do
        a2 <- resp-load-arg args (wrapping-add-u32 cv.rc-arg-offset 2)
        eq-u8 cv.rc-cmd cmd-set && eq-u32 cv.rc-argc 3
          && dma-eq-str buf a0.span-off a0.span-len "SET"
          && dma-eq-str buf a1.span-off a1.span-len "key0"
          && dma-eq-str buf a2.span-off a2.span-len "val00"
      False ->
        eq-u8 cv.rc-cmd cmd-get && eq-u32 cv.rc-argc 2
          && dma-eq-str buf a0.span-off a0.span-len "GET"
          && dma-eq-str buf a1.span-off a1.span-len "key0"
    if ok-one then verify-pipe16 buf cmds args (wrapping-add-u32 i 1) total
      else False

run-part-a1: I64 -> I64 -> [MVar] Bool
run-part-a1 buf scratch = do
  -- 1. Simple String
  n1 <- copy-str-to-dma "+OK\r\n" buf
  v1 <- resp-parse-value buf 0 n1 1
  ok-v1 <- eq-u8 v1.rv-status resp-ok && eq-u8 v1.rv-kind resp-kind-simple-string && eq-u32 v1.rv-consumed n1 && dma-eq-str buf v1.rv-data-off v1.rv-data-len "OK"
  -- 2. Simple Error
  n2 <- copy-str-to-dma "-ERR syntax error\r\n" buf
  v2 <- resp-parse-value buf 0 n2 1
  ok-v2 <- eq-u8 v2.rv-status resp-ok && eq-u8 v2.rv-kind resp-kind-simple-error && eq-u32 v2.rv-consumed n2 && dma-eq-str buf v2.rv-data-off v2.rv-data-len "ERR syntax error"
  -- 3. Integer (0, +42, -42, I64::MAX, I64::MIN)
  n3a <- copy-str-to-dma ":0\r\n" buf
  v3a <- resp-parse-value buf 0 n3a 1
  n3b <- copy-str-to-dma ":+9223372036854775807\r\n" buf
  v3b <- resp-parse-value buf 0 n3b 1
  n3c <- copy-str-to-dma ":-9223372036854775808\r\n" buf
  v3c <- resp-parse-value buf 0 n3c 1
  let ok-v3 = (
    eq-u8 v3a.rv-status resp-ok && eq-u8 v3a.rv-kind resp-kind-integer && eq-i64 v3a.rv-int 0
      && eq-u8 v3b.rv-status resp-ok && eq-u8 v3b.rv-kind resp-kind-integer && eq-i64 v3b.rv-int 9223372036854775807
      && eq-u8 v3c.rv-status resp-ok && eq-u8 v3c.rv-kind resp-kind-integer && eq-i64 v3c.rv-int (-9223372036854775808))
  -- 4. Bulk String (regular, empty, binary-safe with \r\n + \0 + 0xFF, and null $-1)
  n4a <- copy-str-to-dma "$0\r\n\r\n" buf
  v4a <- resp-parse-value buf 0 n4a 1
  n4b <- copy-str-to-dma "$-1\r\n" buf
  v4b <- resp-parse-value buf 0 n4b 1
  _p40 <- raw-store-u8 scratch 97
  _p41 <- raw-store-u8 (wrapping-add-i64 scratch 1) 13
  _p42 <- raw-store-u8 (wrapping-add-i64 scratch 2) 10
  _p43 <- raw-store-u8 (wrapping-add-i64 scratch 3) 0
  _p44 <- raw-store-u8 (wrapping-add-i64 scratch 4) 255
  _p45 <- raw-store-u8 (wrapping-add-i64 scratch 5) 98
  n4c <- resp-write-bulk-raw buf 0 4096 scratch 6
  v4c <- resp-parse-value buf 0 n4c 1
  ok-v4 <- (
    eq-u8 v4a.rv-status resp-ok && eq-u8 v4a.rv-kind resp-kind-bulk-string && eq-u32 v4a.rv-data-len 0
      && eq-u8 v4b.rv-status resp-ok && eq-u8 v4b.rv-kind resp-kind-null-bulk && eq-i64 v4b.rv-int (-1)
      && eq-u8 v4c.rv-status resp-ok && eq-u8 v4c.rv-kind resp-kind-bulk-string && eq-u32 v4c.rv-data-len 6
      && eq-u32 v4c.rv-consumed n4c
      && eq-u8 (raw-load-u8 (wrapping-add-i64 buf (u32-to-i64 v4c.rv-data-off))) 97
      && eq-u8 (raw-load-u8 (wrapping-add-i64 buf (u32-to-i64 (wrapping-add-u32 v4c.rv-data-off 1)))) 13
      && eq-u8 (raw-load-u8 (wrapping-add-i64 buf (u32-to-i64 (wrapping-add-u32 v4c.rv-data-off 2)))) 10
      && eq-u8 (raw-load-u8 (wrapping-add-i64 buf (u32-to-i64 (wrapping-add-u32 v4c.rv-data-off 3)))) 0
      && eq-u8 (raw-load-u8 (wrapping-add-i64 buf (u32-to-i64 (wrapping-add-u32 v4c.rv-data-off 4)))) 255
      && eq-u8 (raw-load-u8 (wrapping-add-i64 buf (u32-to-i64 (wrapping-add-u32 v4c.rv-data-off 5)))) 98)
  -- 5. Array (nested + empty + null *-1)
  n5a <- copy-str-to-dma "*0\r\n" buf
  v5a <- resp-parse-value buf 0 n5a 1
  n5b <- copy-str-to-dma "*-1\r\n" buf
  v5b <- resp-parse-value buf 0 n5b 1
  n5c <- copy-str-to-dma "*2\r\n*1\r\n+nested\r\n:77\r\n" buf
  v5c <- resp-parse-value buf 0 n5c 1
  let ok-v5 = (
    eq-u8 v5a.rv-status resp-ok && eq-u8 v5a.rv-kind resp-kind-array && eq-i64 v5a.rv-int 0
      && eq-u8 v5b.rv-status resp-ok && eq-u8 v5b.rv-kind resp-kind-null-array && eq-i64 v5b.rv-int (-1)
      && eq-u8 v5c.rv-status resp-ok && eq-u8 v5c.rv-kind resp-kind-array && eq-i64 v5c.rv-int 2 && eq-u32 v5c.rv-consumed n5c)
  -- 6. RESP3 Null & 7. RESP3 Boolean
  n6 <- copy-str-to-dma "_\r\n" buf
  v6 <- resp-parse-value buf 0 n6 1
  let ok-v6 = eq-u8 v6.rv-status resp-ok && eq-u8 v6.rv-kind resp-kind-null && eq-u32 v6.rv-consumed 3
  n7a <- copy-str-to-dma "#t\r\n" buf
  v7a <- resp-parse-value buf 0 n7a 1
  n7b <- copy-str-to-dma "#f\r\n" buf
  v7b <- resp-parse-value buf 0 n7b 1
  let ok-v7 = (
    eq-u8 v7a.rv-status resp-ok && eq-u8 v7a.rv-kind resp-kind-bool && eq-u8 v7a.rv-bool 1
      && eq-u8 v7b.rv-status resp-ok && eq-u8 v7b.rv-kind resp-kind-bool && eq-u8 v7b.rv-bool 0)
  ok-v1 && ok-v2 && ok-v3 && ok-v4 && ok-v5 && ok-v6 && ok-v7

run-part-a2: I64 -> [MVar] Bool
run-part-a2 buf = do
  -- 8. RESP3 Double (finite, scientific, inf, -inf, nan)
  n8a <- copy-str-to-dma ",3.14159\r\n" buf
  v8a <- resp-parse-value buf 0 n8a 1
  n8b <- copy-str-to-dma ",-1.25e-10\r\n" buf
  v8b <- resp-parse-value buf 0 n8b 1
  n8c <- copy-str-to-dma ",inf\r\n" buf
  v8c <- resp-parse-value buf 0 n8c 1
  n8d <- copy-str-to-dma ",-inf\r\n" buf
  v8d <- resp-parse-value buf 0 n8d 1
  n8e <- copy-str-to-dma ",nan\r\n" buf
  v8e <- resp-parse-value buf 0 n8e 1
  let ok-v8 = (
    eq-u8 v8a.rv-status resp-ok && eq-u8 v8a.rv-kind resp-kind-double
      && eq-u8 v8b.rv-status resp-ok && eq-u8 v8b.rv-kind resp-kind-double
      && eq-u8 v8c.rv-status resp-ok && eq-u8 v8c.rv-kind resp-kind-double
      && eq-u8 v8d.rv-status resp-ok && eq-u8 v8d.rv-kind resp-kind-double
      && eq-u8 v8e.rv-status resp-ok && eq-u8 v8e.rv-kind resp-kind-double)
  -- 9. RESP3 Big Number
  n9 <- copy-str-to-dma "(3492890328409238509324850943850943825024385\r\n" buf
  v9 <- resp-parse-value buf 0 n9 1
  ok-v9 <- eq-u8 v9.rv-status resp-ok && eq-u8 v9.rv-kind resp-kind-bignum && dma-eq-str buf v9.rv-data-off v9.rv-data-len "3492890328409238509324850943850943825024385"
  -- 10. RESP3 Bulk Error
  n10 <- copy-str-to-dma "!21\r\nSYNTAX invalid syntax\r\n" buf
  v10 <- resp-parse-value buf 0 n10 1
  ok-v10 <- eq-u8 v10.rv-status resp-ok && eq-u8 v10.rv-kind resp-kind-bulk-error && dma-eq-str buf v10.rv-data-off v10.rv-data-len "SYNTAX invalid syntax"
  -- 11. RESP3 Verbatim String
  n11 <- copy-str-to-dma "=15\r\ntxt:Some string\r\n" buf
  v11 <- resp-parse-value buf 0 n11 1
  let enc11 = resp-value-verbatim-enc-span v11
  let pay11 = resp-value-span v11
  ok-v11 <- (
    eq-u8 v11.rv-status resp-ok && eq-u8 v11.rv-kind resp-kind-verbatim && eq-u32 v11.rv-consumed n11
      && dma-eq-str buf enc11.span-off enc11.span-len "txt"
      && dma-eq-str buf pay11.span-off pay11.span-len "Some string")
  -- 12. RESP3 Map (walk all 4 children zero-copy) + byte-by-byte partial reassembly
  n12 <- copy-str-to-dma "%2\r\n+first\r\n:1\r\n+second\r\n#t\r\n" buf
  ok-v12-inc <- check-val-need-more-prefixes buf 0 n12
  v12 <- resp-parse-value buf 0 n12 1
  c0 <- resp-parse-value buf v12.rv-data-off n12 1
  let off1 = wrapping-add-u32 v12.rv-data-off c0.rv-consumed
  c1 <- resp-parse-value buf off1 n12 1
  let off2 = wrapping-add-u32 off1 c1.rv-consumed
  c2 <- resp-parse-value buf off2 n12 1
  let off3 = wrapping-add-u32 off2 c2.rv-consumed
  c3 <- resp-parse-value buf off3 n12 1
  ok-v12 <- (
    ok-v12-inc && eq-u8 v12.rv-status resp-ok && eq-u8 v12.rv-kind resp-kind-map
      && eq-i64 v12.rv-int 2 && eq-u32 v12.rv-aux-off 4 && eq-u32 v12.rv-consumed n12
      && dma-eq-str buf c0.rv-data-off c0.rv-data-len "first"
      && eq-i64 c1.rv-int 1
      && dma-eq-str buf c2.rv-data-off c2.rv-data-len "second"
      && eq-u8 c3.rv-kind resp-kind-bool && eq-u8 c3.rv-bool 1)
  -- 13. RESP3 Set & 14. RESP3 Push
  n13 <- copy-str-to-dma "~3\r\n+orange\r\n+apple\r\n#f\r\n" buf
  v13 <- resp-parse-value buf 0 n13 1
  let ok-v13 = eq-u8 v13.rv-status resp-ok && eq-u8 v13.rv-kind resp-kind-set && eq-i64 v13.rv-int 3 && eq-u32 v13.rv-consumed n13
  n14 <- copy-str-to-dma ">3\r\n+pubsub\r\n+message\r\n$5\r\nhello\r\n" buf
  v14 <- resp-parse-value buf 0 n14 1
  let ok-v14 = eq-u8 v14.rv-status resp-ok && eq-u8 v14.rv-kind resp-kind-push && eq-i64 v14.rv-int 3 && eq-u32 v14.rv-consumed n14
  ok-v8 && ok-v9 && ok-v10 && ok-v11 && ok-v12 && ok-v13 && ok-v14

run-part-b: I64 -> [MVar] Bool
run-part-b buf = do
  ok-swar1 <- (
    check-cmd-match buf "GET" cmd-get && check-cmd-match buf "gEt" cmd-get
      && check-cmd-match buf "SET" cmd-set && check-cmd-match buf "set" cmd-set
      && check-cmd-match buf "DEL" cmd-del && check-cmd-match buf "DeL" cmd-del
      && check-cmd-match buf "TTL" cmd-ttl && check-cmd-match buf "ttl" cmd-ttl
      && check-cmd-match buf "MGET" cmd-mget && check-cmd-match buf "mGeT" cmd-mget
      && check-cmd-match buf "MSET" cmd-mset && check-cmd-match buf "mset" cmd-mset
      && check-cmd-match buf "INCR" cmd-incr && check-cmd-match buf "InCr" cmd-incr
      && check-cmd-match buf "DECR" cmd-decr && check-cmd-match buf "decr" cmd-decr)
  ok-swar2 <- (
    check-cmd-match buf "EXPIRE" cmd-expire && check-cmd-match buf "ExPiRe" cmd-expire
      && check-cmd-match buf "EXISTS" cmd-exists && check-cmd-match buf "exists" cmd-exists
      && check-cmd-match buf "PING" cmd-ping && check-cmd-match buf "PiNg" cmd-ping
      && check-cmd-match buf "HELLO" cmd-hello && check-cmd-match buf "hElLo" cmd-hello
      && check-cmd-match buf "QUIT" cmd-quit && check-cmd-match buf "quit" cmd-quit
      && check-cmd-match buf "COMMAND" cmd-command && check-cmd-match buf "CoMmAnD" cmd-command
      && check-cmd-match buf "INFO" cmd-info && check-cmd-match buf "iNfO" cmd-info
      && check-cmd-match buf "G@T" cmd-unknown && check-cmd-match buf "GETX" cmd-unknown
      && check-cmd-match buf "SET1" cmd-unknown && check-cmd-match buf "PING!" cmd-unknown
      && check-cmd-match buf "CUSTOMCMD" cmd-unknown && check-cmd-match buf "" cmd-unknown)
  ok-swar1 && ok-swar2

run-part-cd: I64 -> I64 -> I64 -> I64 -> [MVar] Bool
run-part-cd buf cmds args scratch = do
  ni1 <- copy-str-to-dma "PING\r\n" buf
  ok-inl1 <- check-cmd-need-more-prefixes buf args 0 ni1
  ci1 <- resp-parse-command buf 0 ni1 2 args 0 16
  ni2 <- copy-str-to-dma "  get   mykey  \r\n" buf
  ci2 <- resp-parse-command buf 0 ni2 2 args 0 16
  a20 <- resp-load-arg args 0
  a21 <- resp-load-arg args 1
  ok-inl2 <- (
    eq-u8 ci2.rc-status resp-ok && eq-u8 ci2.rc-cmd cmd-get && eq-u32 ci2.rc-argc 2
      && dma-eq-str buf a20.span-off a20.span-len "get"
      && dma-eq-str buf a21.span-off a21.span-len "mykey")
  ni3 <- copy-str-to-dma "SET k1 \"hello world\"\r\n" buf
  ci3 <- resp-parse-command buf 0 ni3 2 args 0 16
  a32 <- resp-load-arg args 2
  ok-inl <- (
    ok-inl1 && eq-u8 ci1.rc-status resp-ok && eq-u8 ci1.rc-cmd cmd-ping && eq-u8 ci1.rc-is-inline 1 && eq-u32 ci1.rc-argc 1
      && ok-inl2
      && eq-u8 ci3.rc-status resp-ok && eq-u8 ci3.rc-cmd cmd-set && eq-u32 ci3.rc-argc 3
      && dma-eq-str buf a32.span-off a32.span-len "hello world")
  p-mb0 <- resp-write-array-header buf 0 4096 3
  l-set <- copy-str-to-dma "SET" scratch
  p-mb1 <- resp-write-bulk-raw buf p-mb0 4096 scratch l-set
  l-key <- copy-str-to-dma "bin:key" scratch
  p-mb2 <- resp-write-bulk-raw buf p-mb1 4096 scratch l-key
  _bv0 <- raw-store-u8 scratch 0
  _bv1 <- raw-store-u8 (wrapping-add-i64 scratch 1) 13
  _bv2 <- raw-store-u8 (wrapping-add-i64 scratch 2) 10
  _bv3 <- raw-store-u8 (wrapping-add-i64 scratch 3) 42
  p-mb3 <- resp-write-bulk-raw buf p-mb2 4096 scratch 4
  ok-mb-inc <- check-cmd-need-more-prefixes buf args 0 p-mb3
  p16-len <- build-pipe16 buf 0 0 16
  br16 <- resp-extract-pipeline-batch buf 0 p16-len 9 cmds 32 args 128 16
  ok-p16 <- (
    eq-u8 br16.rb-status resp-ok
      && eq-u32 br16.rb-parsed-count 16
      && eq-u32 br16.rb-bytes-consumed p16-len
      && eq-u32 br16.rb-total-args 40
      && verify-pipe16 buf cmds args 0 16)
  part-n <- copy-str-to-dma "*2\r\n$3\r\nGE" (wrapping-add-i64 buf (u32-to-i64 p16-len))
  br16p <- resp-extract-pipeline-batch buf 0 (wrapping-add-u32 p16-len part-n) 9 cmds 32 args 128 16
  let ok-p16-partial = eq-u8 br16p.rb-status resp-need-more && eq-u32 br16p.rb-parsed-count 16 && eq-u32 br16p.rb-bytes-consumed p16-len
  ok-inl && ok-mb-inc && ok-p16 && ok-p16-partial

run-part-e: I64 -> I64 -> [MVar] Bool
run-part-e tx scratch = do
  w0 <- resp-write-ok tx 0 512
  w1 <- resp-write-pong tx w0 512
  w2 <- resp-write-null-v2 tx w1 512
  w3 <- resp-write-null-v3 tx w2 512
  w4 <- resp-write-int tx w3 512 0
  w5 <- resp-write-int tx w4 512 1
  w6 <- resp-write-int tx w5 512 (-9223372036854775808)
  w7 <- resp-write-int tx w6 512 9223372036854775807
  w8 <- resp-write-bool tx w7 512 True
  w9 <- resp-write-bool tx w8 512 False
  s-hi <- copy-str-to-dma "hi" scratch
  w10 <- resp-write-simple-str tx w9 512 scratch s-hi
  s-err <- copy-str-to-dma "ERR bad" scratch
  w11 <- resp-write-error tx w10 512 scratch s-err
  s-bulk <- copy-str-to-dma "world" scratch
  w12 <- resp-write-bulk-raw tx w11 512 scratch s-bulk
  w13 <- resp-write-array-header tx w12 512 2
  w14 <- resp-write-map-header tx w13 512 1
  dma-eq-str tx 0 w14 "+OK\r\n+PONG\r\n$-1\r\n_\r\n:0\r\n:1\r\n:-9223372036854775808\r\n:9223372036854775807\r\n#t\r\n#f\r\n+hi\r\n-ERR bad\r\n$5\r\nworld\r\n*2\r\n%1\r\n"
    && gt-u32 (resp-write-ok tx 0 4) 4
    && gt-u32 (resp-write-pong tx 0 6) 6
    && gt-u32 (resp-write-int tx 0 3 0) 3

run-part-f: I64 -> I64 -> [MVar] Bool
run-part-f buf args = do
  d01 <- expect-val-err buf "$-2\r\n" resp-err-bad-bulk-len
  d02 <- expect-val-err buf "$-999\r\n" resp-err-bad-bulk-len
  d03 <- expect-val-err buf "*-2\r\n" resp-err-bad-bulk-len
  d04 <- expect-val-err buf "!-1\r\n" resp-err-bad-bulk-len
  d05 <- expect-val-err buf "=-1\r\n" resp-err-bad-bulk-len
  d06 <- expect-val-err buf "%-1\r\n" resp-err-bad-bulk-len
  d07 <- expect-val-err buf "~-1\r\n" resp-err-bad-bulk-len
  d08 <- expect-val-err buf ">-1\r\n" resp-err-bad-bulk-len
  d09 <- expect-val-err buf ":9223372036854775808\r\n" resp-err-int-overflow
  d10 <- expect-val-err buf ":-9223372036854775809\r\n" resp-err-int-overflow
  d11 <- expect-val-err buf "$99999999999999999999\r\n" resp-err-int-overflow
  d12 <- expect-val-err buf "$536870913\r\n" resp-err-bad-bulk-len
  d13 <- expect-val-err buf "$3\r\nfooXX" resp-err-missing-crlf
  d14 <- expect-val-err buf "$3\r\nfoo\rX" resp-err-missing-crlf
  d15 <- expect-val-err buf "$3\r\nfoo\n" resp-err-bare-lf
  d16 <- expect-val-err buf "+OK\n" resp-err-bare-lf
  d17 <- expect-val-err buf "+OK\rX" resp-err-missing-crlf
  d18 <- expect-val-err buf "$abc\r\n" resp-err-bad-int
  d19 <- expect-val-err buf "$+3\r\nabc\r\n" resp-err-bad-int
  d20 <- expect-val-err buf ":\r\n" resp-err-bad-int
  d21 <- expect-val-err buf "_extra\r\n" resp-err-bad-null
  d22 <- expect-val-err buf "#true\r\n" resp-err-bad-bool
  d23 <- expect-val-err buf "#x\r\n" resp-err-bad-bool
  d24 <- expect-val-err buf ",1.2.3\r\n" resp-err-bad-double
  d25 <- expect-val-err buf "(123abc\r\n" resp-err-bad-bignum
  d26 <- expect-val-err buf "=3\r\ntxt\r\n" resp-err-bad-verbatim
  d27 <- expect-val-err buf "=5\r\ntxt-a\r\n" resp-err-bad-verbatim
  d28 <- expect-val-err buf "?invalid\r\n" resp-err-invalid-prefix
  d29 <- expect-cmd-err buf args "*9\r\n$1\r\na\r\n" 8 resp-err-too-many-args
  d30 <- expect-cmd-err buf args "*1\r\n$-1\r\n" 8 resp-err-bad-bulk-len
  d31 <- expect-cmd-err buf args "*1\r\n+PING\r\n" 8 resp-err-bad-cmd-arg
  d32 <- expect-cmd-err buf args "PING\n" 8 resp-err-bare-lf
  d33 <- expect-cmd-err buf args "SET k \"unterminated\r\n" 8 resp-err-bad-inline
  d34 <- expect-cmd-err buf args "*-1\r\n" 8 resp-err-bad-bulk-len
  d35 <- expect-cmd-err buf args "*0\r\n" 8 resp-err-bad-cmd-arg
  deep-len <- write-deep-arrays buf 0 0 66
  rv-deep <- resp-parse-value buf 0 deep-len 0
  let d36 = eq-u8 rv-deep.rv-status resp-err-depth-limit
  d01 && d02 && d03 && d04 && d05 && d06 && d07 && d08 && d09 && d10 && d11 && d12
    && d13 && d14 && d15 && d16 && d17 && d18 && d19 && d20 && d21 && d22 && d23 && d24
    && d25 && d26 && d27 && d28 && d29 && d30 && d31 && d32 && d33 && d34 && d35 && d36

main: [IO, MVar] Int
main = do
  dma <- engine-dma-alloc 32768 4096
  if eq-u64 dma 0 then 99
    else do
      let buf = wrapping-u64-to-i64 dma
      let cmds = wrapping-add-i64 buf 8192
      let args = wrapping-add-i64 buf 12288
      let tx = wrapping-add-i64 buf 16384
      let scratch = wrapping-add-i64 buf 24576
      ok-a1 <- run-part-a1 buf scratch
      ok-a2 <- run-part-a2 buf
      ok-b <- run-part-b buf
      ok-cd <- run-part-cd buf cmds args scratch
      ok-e <- run-part-e tx scratch
      ok-f <- run-part-f buf args
      _ <- engine-dma-free dma 32768
      if not ok-a1 then 10
        else if not ok-a2 then 11
        else if not ok-b then 12
        else if not ok-cd then 13
        else if not ok-e then 15
        else if not ok-f then 16
        else 0
"##;
    build_and_run_leak_checked("conformance-pipelining-dos", src, 0);
}

// =========================================================================
// 3. 1,000-trial Effect.Test.Property differential round-trip fuzz suite over
//    randomized RESP2/RESP3 commands, binary payloads & arbitrary split points
// =========================================================================

#[test]
fn property_1000_trial_differential_resp_roundtrip_and_splits() {
    let src = r##"
import data/bool
import data/bytes
import data/list
import data/machine
import data/nat
import data/option
import data/result
import data/string
import effect/test/property
import engine/types
import prim/atomic
import store/kv/resp

-- Structured generated command case for Property differential fuzzing
data GenCmdCase = {
  gc-cmd-idx: Nat,
  gc-case-mask: Nat,
  gc-args: List (List Nat),
  gc-split-pct: Nat,

}
-- Structured generated RESP3 value case for Property differential fuzzing
data GenValCase = {
  gv-kind-sel: Nat,
  gv-int-sign: Bool,
  gv-int-mag: Nat,
  gv-bool: Bool,
  gv-payload: List Nat,
  gv-split-pct: Nat,

}
-- Byte generator biased to exercise binary-safe tricky bytes (\0, \r, \n, *, $, 0xFF)
gen-tricky-byte: Gen Nat
gen-tricky-byte = gen-one-of [
  gen-pure 0,
  gen-pure 10,
  gen-pure 13,
  gen-pure 36,
  gen-pure 42,
  gen-pure 58,
  gen-pure 255,
  gen-range 32 126
]

-- Safe simple-line byte generator (no \r or \n)
gen-simple-byte: Gen Nat
gen-simple-byte = gen-range 32 126

gen-cmd-case: Gen GenCmdCase
gen-cmd-case =
  gen-bind (gen-range 0 15) (\cmd-idx ->
  gen-bind (gen-nat 127) (\cmask ->
  gen-bind (gen-list 4 (gen-list 16 gen-tricky-byte)) (\extra-args ->
  gen-map (\sp -> GenCmdCase cmd-idx cmask extra-args sp) (gen-range 1 99))))

gen-val-case: Gen GenValCase
gen-val-case =
  gen-bind (gen-range 0 12) (\ksel ->
  gen-bind gen-bool (\sgn ->
  gen-bind (gen-nat 1000000000) (\mag ->
  gen-bind gen-bool (\bv ->
  gen-bind (gen-list 16 gen-tricky-byte) (\pay ->
  gen-map (\sp -> GenValCase ksel sgn mag bv pay sp) (gen-range 1 99))))))

cmd-name-for: Nat -> String
cmd-name-for idx =
  if idx == 1 then "GET"
  else if idx == 2 then "SET"
  else if idx == 3 then "DEL"
  else if idx == 4 then "MGET"
  else if idx == 5 then "MSET"
  else if idx == 6 then "INCR"
  else if idx == 7 then "DECR"
  else if idx == 8 then "EXPIRE"
  else if idx == 9 then "TTL"
  else if idx == 10 then "EXISTS"
  else if idx == 11 then "PING"
  else if idx == 12 then "HELLO"
  else if idx == 13 then "QUIT"
  else if idx == 14 then "COMMAND"
  else if idx == 15 then "INFO"
  else "XCUSTOM"

nat-to-i64-safe: Nat -> I64
nat-to-i64-safe n = if n <= 9223372036854775807 then nat-to-i64 n else 0

nat-to-u32-safe: Nat -> U32
nat-to-u32-safe n = wrapping-i64-to-u32 (nat-to-i64-safe n)

nat-to-u8-safe: Nat -> U8
nat-to-u8-safe n = wrapping-i64-to-u8 (nat-to-i64-safe n)

expected-cmd-code: Nat -> U8
expected-cmd-code idx =
  if idx <= 15 then nat-to-u8-safe idx
  else cmd-unknown

-- Write command name into `dst` toggling ASCII case bits using `mask`.
write-cased-name: Bytes -> Nat -> Nat -> I64 -> Nat -> [MVar] Unit
write-cased-name b i n dst mask =
  if i >= n then ()
  else if i < bytes-len b then do
    let ch = bytes-get-u8 b i
    let bit = bit-and-u32 (wrapping-shr-u32 (nat-to-u32-safe mask) (nat-to-u32-safe i)) 1
    let out-ch = if eq-u32 bit 1 then bit-or-u8 ch 32 else ch
    _ <- raw-store-u8 (wrapping-add-i64 dst (nat-to-i64-safe i)) out-ch
    write-cased-name b (i + 1) n dst mask
  else ()

write-nat-list-to-dma: List Nat -> I64 -> U32 -> [MVar] U32
write-nat-list-to-dma xs dst off = case xs of
  Nil -> off
  Cons b rest -> do
    _ <- raw-store-u8 (wrapping-add-i64 dst (u32-to-i64 off)) (nat-to-u8-safe b)
    write-nat-list-to-dma rest dst (wrapping-add-u32 off 1)

-- Strip \r and \n when writing simple strings / errors
write-simple-list-to-dma: List Nat -> I64 -> U32 -> [MVar] U32
write-simple-list-to-dma xs dst off = case xs of
  Nil -> off
  Cons b rest -> do
    let b8 = nat-to-u8-safe b
    let safe = if eq-u8 b8 10 || eq-u8 b8 13 then 95 else b8
    _ <- raw-store-u8 (wrapping-add-i64 dst (u32-to-i64 off)) safe
    write-simple-list-to-dma rest dst (wrapping-add-u32 off 1)

eq-dma-nat-list: I64 -> U32 -> List Nat -> [MVar] Bool
eq-dma-nat-list base off xs = case xs of
  Nil -> True
  Cons b rest -> do
    got <- raw-load-u8 (wrapping-add-i64 base (u32-to-i64 off))
    if eq-u8 got (nat-to-u8-safe b) then
      eq-dma-nat-list base (wrapping-add-u32 off 1) rest
      else False

eq-dma-simple-list: I64 -> U32 -> List Nat -> [MVar] Bool
eq-dma-simple-list base off xs = case xs of
  Nil -> True
  Cons b rest -> do
    let b8 = nat-to-u8-safe b
    let safe = if eq-u8 b8 10 || eq-u8 b8 13 then 95 else b8
    got <- raw-load-u8 (wrapping-add-i64 base (u32-to-i64 off))
    if eq-u8 got safe then eq-dma-simple-list base (wrapping-add-u32 off 1) rest
      else False

list-length: forall a. List a -> U32
list-length xs = case xs of
  Nil -> 0
  Cons _ r -> wrapping-add-u32 1 (list-length r)

encode-extra-args: I64 -> U32 -> I64 -> List (List Nat) -> [MVar] U32
encode-extra-args buf pos scratch xss = case xss of
  Nil -> pos
  Cons xs rest -> do
    len <- write-nat-list-to-dma xs scratch 0
    p1 <- resp-write-bulk-raw buf pos 4096 scratch len
    encode-extra-args buf p1 scratch rest

verify-extra-args: I64 -> I64 -> U32 -> List (List Nat) -> [MVar] Bool
verify-extra-args buf args idx xss = case xss of
  Nil -> True
  Cons xs rest -> do
    sp <- resp-load-arg args idx
    let exp-len = list-length xs
    if ne-u32 sp.span-len exp-len then False
      else if not (eq-dma-nat-list buf sp.span-off xs) then False
      else verify-extra-args buf args (wrapping-add-u32 idx 1) rest

-- Differential check of one generated RESP command + arbitrary split boundary + pipeline batch
check-one-cmd: I64 -> I64 -> I64 -> I64 -> GenCmdCase -> [MVar] Bool
check-one-cmd buf cmds args scratch gc = do
  let argc = wrapping-add-u32 1 (list-length gc.gc-args)
  p0 <- resp-write-array-header buf 0 4096 argc
  let name-b = string-to-bytes (cmd-name-for gc.gc-cmd-idx)
  let name-n = bytes-len name-b
  _wn <- write-cased-name name-b 0 name-n scratch gc.gc-case-mask
  p1 <- resp-write-bulk-raw buf p0 4096 scratch (nat-to-u32-safe name-n)
  total <- encode-extra-args buf p1 scratch gc.gc-args
  if gt-u32 total 4096 then False
    else do
      -- Arbitrary split boundary must yield RespNeedMore
      let split-raw = div-u32 (wrapping-mul-u32 total (nat-to-u32-safe gc.gc-split-pct)) 100
      let split = if eq-u32 split-raw 0 then 1 else if ge-u32 split-raw total then wrapping-sub-u32 total 1 else split-raw
      cv-part <- resp-parse-command buf 0 split 4 args 0 16
      if ne-u8 cv-part.rc-status resp-need-more then False
        else do
          -- Full command must decode identically
          cv <- resp-parse-command buf 0 total 4 args 0 16
          ok-single <- (
            eq-u8 cv.rc-status resp-ok
              && eq-u8 cv.rc-cmd (expected-cmd-code gc.gc-cmd-idx)
              && eq-u32 cv.rc-argc argc
              && eq-u32 cv.rc-consumed total
              && verify-extra-args buf args 1 gc.gc-args)
          if not ok-single then False
            else do
              -- Duplicate command back-to-back into a 2-command pipeline + split second command
              _dup <- copy-dma-range (wrapping-add-i64 buf (u32-to-i64 total)) buf total
              let split2 = wrapping-add-u32 total split
              br-part <- resp-extract-pipeline-batch buf 0 split2 4 cmds 8 args 64 16
              br-full <- resp-extract-pipeline-batch buf 0 (wrapping-add-u32 total total) 4 cmds 8 args 64 16
              eq-u8 br-part.rb-status resp-need-more
                && eq-u32 br-part.rb-parsed-count 1
                && eq-u32 br-part.rb-bytes-consumed total
                && eq-u8 br-full.rb-status resp-ok
                && eq-u32 br-full.rb-parsed-count 2
                && eq-u32 br-full.rb-bytes-consumed (wrapping-add-u32 total total)

copy-dma-range: I64 -> I64 -> U32 -> [MVar] Unit
copy-dma-range dst src rem =
  if eq-u32 rem 0 then ()
  else do
    v <- raw-load-u8 src
    _ <- raw-store-u8 dst v
    copy-dma-range (wrapping-add-i64 dst 1) (wrapping-add-i64 src 1) (wrapping-sub-u32 rem 1)

-- Differential check of one generated RESP2/RESP3 value + split boundary
check-one-val: I64 -> I64 -> GenValCase -> [MVar] Bool
check-one-val buf scratch gv = do
  let k = gv.gv-kind-sel
  enc-len <- if k == 0 then do
      n <- write-simple-list-to-dma gv.gv-payload scratch 0
      resp-write-simple-str buf 0 4096 scratch n
    else if k == 1 then do
      n <- write-simple-list-to-dma gv.gv-payload scratch 0
      resp-write-error buf 0 4096 scratch n
    else if k == 2 then do
      let iv = if gv.gv-int-sign then wrapping-neg-i64 (nat-to-i64-safe gv.gv-int-mag) else nat-to-i64-safe gv.gv-int-mag
      resp-write-int buf 0 4096 iv
    else if k == 3 then do
      n <- write-nat-list-to-dma gv.gv-payload scratch 0
      resp-write-bulk-raw buf 0 4096 scratch n
    else if k == 4 then resp-write-null-v2 buf 0 4096
    else if k == 5 then resp-write-null-array buf 0 4096
    else if k == 6 then resp-write-null-v3 buf 0 4096
    else if k == 7 then resp-write-bool buf 0 4096 gv.gv-bool
    else if k == 8 then do
      n <- write-nat-list-to-dma gv.gv-payload scratch 0
      resp-write-bulk-error buf 0 4096 scratch n
    else if k == 9 then do
      _e0 <- raw-store-u8 scratch 116
      _e1 <- raw-store-u8 (wrapping-add-i64 scratch 1) 120
      _e2 <- raw-store-u8 (wrapping-add-i64 scratch 2) 116
      let pay-addr = wrapping-add-i64 scratch 16
      n <- write-nat-list-to-dma gv.gv-payload pay-addr 0
      resp-write-verbatim buf 0 4096 scratch pay-addr n
    else if k == 10 then do
      -- Map with 1 pair: +k -> bulk(payload)
      p0 <- resp-write-map-header buf 0 4096 1
      p1 <- resp-write-ok buf p0 4096
      n <- write-nat-list-to-dma gv.gv-payload scratch 0
      resp-write-bulk-raw buf p1 4096 scratch n
    else if k == 11 then do
      -- Set with 2 elements: #t, :mag
      p0 <- resp-write-set-header buf 0 4096 2
      p1 <- resp-write-bool buf p0 4096 gv.gv-bool
      resp-write-int buf p1 4096 (nat-to-i64-safe gv.gv-int-mag)
    else do
      -- Push with 2 elements: +pubsub, bulk(payload)
      p0 <- resp-write-push-header buf 0 4096 2
      p1 <- resp-write-pong buf p0 4096
      n <- write-nat-list-to-dma gv.gv-payload scratch 0
      resp-write-bulk-raw buf p1 4096 scratch n
  if gt-u32 enc-len 4096 || eq-u32 enc-len 0 then False
    else do
      let split-raw = div-u32 (wrapping-mul-u32 enc-len (nat-to-u32-safe gv.gv-split-pct)) 100
      let split = if eq-u32 split-raw 0 then 1 else if ge-u32 split-raw enc-len then wrapping-sub-u32 enc-len 1 else split-raw
      rv-part <- resp-parse-value buf 0 split 6
      if ne-u8 rv-part.rv-status resp-need-more then False
        else do
          rv <- resp-parse-value buf 0 enc-len 6
          if ne-u8 rv.rv-status resp-ok || ne-u32 rv.rv-consumed enc-len then False
            else if k == 0 then eq-u8 rv.rv-kind resp-kind-simple-string && eq-dma-simple-list buf rv.rv-data-off gv.gv-payload
            else if k == 1 then eq-u8 rv.rv-kind resp-kind-simple-error && eq-dma-simple-list buf rv.rv-data-off gv.gv-payload
            else if k == 2 then
              let iv = if gv.gv-int-sign then wrapping-neg-i64 (nat-to-i64-safe gv.gv-int-mag) else nat-to-i64-safe gv.gv-int-mag in
              eq-u8 rv.rv-kind resp-kind-integer && eq-i64 rv.rv-int iv
            else if k == 3 then eq-u8 rv.rv-kind resp-kind-bulk-string && eq-u32 rv.rv-data-len (list-length gv.gv-payload) && eq-dma-nat-list buf rv.rv-data-off gv.gv-payload
            else if k == 4 then eq-u8 rv.rv-kind resp-kind-null-bulk && eq-i64 rv.rv-int (-1)
            else if k == 5 then eq-u8 rv.rv-kind resp-kind-null-array && eq-i64 rv.rv-int (-1)
            else if k == 6 then eq-u8 rv.rv-kind resp-kind-null
            else if k == 7 then eq-u8 rv.rv-kind resp-kind-bool && eq-u8 rv.rv-bool (if gv.gv-bool then 1 else 0)
            else if k == 8 then eq-u8 rv.rv-kind resp-kind-bulk-error && eq-dma-nat-list buf rv.rv-data-off gv.gv-payload
            else if k == 9 then eq-u8 rv.rv-kind resp-kind-verbatim && eq-u32 rv.rv-data-len (list-length gv.gv-payload) && eq-dma-nat-list buf rv.rv-data-off gv.gv-payload
            else if k == 10 then eq-u8 rv.rv-kind resp-kind-map && eq-i64 rv.rv-int 1 && eq-u32 rv.rv-aux-off 2
            else if k == 11 then eq-u8 rv.rv-kind resp-kind-set && eq-i64 rv.rv-int 2
            else eq-u8 rv.rv-kind resp-kind-push && eq-i64 rv.rv-int 2

-- Drive 1,000 live Property choice-stream trials for both commands and values!
run-prop-dma-trials: I64 -> I64 -> I64 -> I64 -> PropSeed -> U32 -> U32 -> [MVar] Bool
run-prop-dma-trials buf cmds args scratch seed trial total =
  if ge-u32 trial total then True
  else
    case gen-run-live seed 512 gen-cmd-case of
      None -> False
      Some (gc, _, seed1) ->
        if not (check-one-cmd buf cmds args scratch gc) then False
        else
          case gen-run-live seed1 512 gen-val-case of
            None -> False
            Some (gv, _, seed2) ->
              if not (check-one-val buf scratch gv) then False
              else run-prop-dma-trials buf cmds args scratch seed2 (wrapping-add-u32 trial 1) total

main: [IO, MVar] Int
main =
  -- 1. Pure 1,000-trial `prop-check-with` over enum/code bijections
  let cfg = PropConfig 1000 128 40 (prop-seed 6379) in
  let prop-codes = (\p -> case p of
    (s, k) ->
      let s8 = nat-to-u8-safe s in
      let k8 = nat-to-u8-safe k in
      eq-u8 (resp-status-to-u8 (resp-status-from-u8 s8)) s8
        && eq-u8 (resp-val-kind-to-u8 (resp-val-kind-from-u8 k8)) k8
        && eq-u8 (resp-cmd-kind-to-u8 (resp-cmd-kind-from-u8 k8)) k8) in
  case prop-check-with cfg (gen-pair (gen-range 0 17) (gen-range 0 15)) prop-codes of
    Err _ -> 1
    Ok _ -> do
      -- 2. 1,000-trial Property-driven differential DMA round-trip + split-boundary fuzzing
      dma <- engine-dma-alloc 16384 4096
      if eq-u64 dma 0 then 2
        else do
          let buf = wrapping-u64-to-i64 dma
          let cmds = wrapping-add-i64 buf 8192
          let args = wrapping-add-i64 buf 10240
          let scratch = wrapping-add-i64 buf 12288
          ok <- run-prop-dma-trials buf cmds args scratch (prop-seed 6379) 0 1000
          _ <- engine-dma-free dma 16384
          if ok then 0 else 3
"##;
    build_and_run_leak_checked("property-1000-diff", src, 0);
}

// =========================================================================
// 4. Steady-state 100,000 pipelined GET/SET parse + response-encode loop
//    asserting allocs == 0, atomic_rc == 0, and leaked == 0
// =========================================================================

#[test]
fn steady_state_100000_pipelined_get_set_zero_alloc_hot_loop() {
    let src = r##"
import data/bool
import data/bytes
import data/machine
import data/nat
import data/string
import engine/types
import prim/atomic
import store/kv/resp

copy-str-to-dma: String -> I64 -> [MVar] U32
copy-str-to-dma s dst = do
  let b = string-to-bytes s
  let n = bytes-len b
  _ <- copy-bytes-to-dma b 0 dst n
  wrapping-i64-to-u32 (nat-to-i64 n)

copy-bytes-to-dma: Bytes -> Nat -> I64 -> Nat -> [MVar] Unit
copy-bytes-to-dma b i dst n =
  if i >= n then ()
  else if i < bytes-len b then do
    _ <- raw-store-u8 (wrapping-add-i64 dst (nat-to-i64 i)) (bytes-get-u8 b i)
    copy-bytes-to-dma b (i + 1) dst n
  else ()

build-pipe16: I64 -> U32 -> U32 -> U32 -> [MVar] U32
build-pipe16 buf pos i total =
  if ge-u32 i total then pos
  else do
    let wire = if eq-u32 (rem-u32 i 2) 0 then "*3\r\n$3\r\nSET\r\n$8\r\nkey:0001\r\n$8\r\nval:0001\r\n" else "*2\r\n$3\r\nGET\r\n$8\r\nkey:0001\r\n"
    n <- copy-str-to-dma wire (wrapping-add-i64 buf (u32-to-i64 pos))
    build-pipe16 buf (wrapping-add-u32 pos n) (wrapping-add-u32 i 1) total

-- Coalesce responses for all `n` parsed commands in the batch directly into `tx`.
#[no-alloc]
encode-batch-responses: I64 -> U32 -> U32 -> I64 -> U32 -> U32 -> I64 -> U32 -> [MVar] U32
encode-batch-responses cmds i n tx tx-pos tx-cap val-addr val-len =
  if ge-u32 i n then tx-pos
  else do
    cv <- resp-load-cmd cmds i
    next-pos <- if eq-u8 cv.rc-cmd cmd-set then resp-write-ok tx tx-pos tx-cap
      else if eq-u8 cv.rc-cmd cmd-get then resp-write-bulk-raw tx tx-pos tx-cap val-addr val-len
      else resp-write-null-v2 tx tx-pos tx-cap
    encode-batch-responses cmds (wrapping-add-u32 i 1) n tx next-pos tx-cap val-addr val-len

-- 6,250 batches x 16 pipelined GET/SET commands = 100,000 parsed & encoded ops.
-- 100% #[no-alloc]: MUST execute with 0 heap allocations and 0 atomic RC ops!
#[no-alloc]
hot-loop100000: I64 -> U32 -> I64 -> I64 -> I64 -> I64 -> U32 -> U32 -> U32 -> U32 -> [MVar] U32
hot-loop100000 rx rx-len cmds args tx val-addr val-len batch limit acc-cmds =
  if ge-u32 batch limit then acc-cmds
  else do
    br <- resp-extract-pipeline-batch rx 0 rx-len 0 cmds 16 args 64 16
    if ne-u8 br.rb-status resp-ok then 0
      else if ne-u32 br.rb-parsed-count 16 then 0
      else if ne-u32 br.rb-bytes-consumed rx-len then 0
      else do
        tx-len <- encode-batch-responses cmds 0 16 tx 0 4096 val-addr val-len
        if gt-u32 tx-len 4096 then 0
          else if eq-u32 tx-len 0 then 0
          else hot-loop100000 rx rx-len cmds args tx val-addr val-len (wrapping-add-u32 batch 1) limit (wrapping-add-u32 acc-cmds br.rb-parsed-count)

main: [IO, MVar] Int
main = do
  dma <- engine-dma-alloc 16384 4096
  if eq-u64 dma 0 then 99
    else do
      let rx = wrapping-u64-to-i64 dma
      let cmds = wrapping-add-i64 rx 4096
      let args = wrapping-add-i64 rx 6144
      let tx = wrapping-add-i64 rx 8192
      let val-addr = wrapping-add-i64 rx 12288
      val-len <- copy-str-to-dma "val:0001" val-addr
      rx-len <- build-pipe16 rx 0 0 16

      -- Warmup 1 batch before resetting counters
      _warm <- hot-loop100000 rx rx-len cmds args tx val-addr val-len 0 1 0

      _rst <- engine-thread-counters-reset ()
      total-cmds <- hot-loop100000 rx rx-len cmds args tx val-addr val-len 0 6250 0
      allocs <- engine-thread-alloc-count ()
      atomic-rcs <- engine-thread-atomic-rc-count ()
      _f <- engine-dma-free dma 16384
      if ne-u32 total-cmds 100000 then 10
        else if ne-u64 allocs 0 then 11
        else if ne-u64 atomic-rcs 0 then 12
        else 0
"##;
    let dir = fresh_dir("hot-100k");
    std::fs::write(dir.join("Main.cinch"), src).expect("write Main.cinch");
    let exe = dir.join("resp-hot-100k");
    let opts = DriverOptions::default();
    common::drive_with_profile_opts(
        Mode::Build,
        StageMode::Refresh,
        &dir,
        "Main.cinch",
        Some(exe.clone()),
        &TargetProfile::native(),
        &opts,
    )
    .expect("build hot-100k");

    let t0 = Instant::now();
    let out = Command::new(&exe)
        .env("CINCH_RC_DEBUG", "1")
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_HEAP_LIMIT", "128M")
        .output()
        .expect("run hot-100k");
    let elapsed = t0.elapsed();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(
        out.status.code(),
        Some(0),
        "hot-100k failed: exit {:?}\nstdout:\n{stdout}\nstderr:\n{stderr}",
        out.status.code()
    );
    assert!(
        stderr.contains("cinch-leak: live=0 immortal=0 leaked=0"),
        "hot-100k expected clean leak check (`leaked=0`), got stderr:\n{stderr}"
    );
    let ops_per_sec = 100_000.0 / elapsed.as_secs_f64();
    eprintln!(
        "[Store.Kv.Resp 100k pipelined GET/SET] elapsed={:.2}ms (~{:.2}M cmds/s end-to-end incl. process launch) allocs=0 atomic_rc=0 leaked=0",
        elapsed.as_secs_f64() * 1000.0,
        ops_per_sec / 1_000_000.0
    );
}

// =========================================================================
// 5. SWAR & 2-way speculative SIMD-split adversarial / boundary differential
// =========================================================================

#[test]
fn swar_dual_stream_adversarial_and_boundary_differential() {
    let src = r##"
import data/bool
import data/bytes
import data/machine
import data/nat
import data/string
import engine/types
import prim/atomic
import store/kv/resp

copy-str-to-dma: String -> I64 -> [MVar] U32
copy-str-to-dma s dst = do
  let b = string-to-bytes s
  let n = bytes-len b
  _ <- copy-bytes-to-dma b 0 dst n
  wrapping-i64-to-u32 (nat-to-i64 n)

copy-bytes-to-dma: Bytes -> Nat -> I64 -> Nat -> [MVar] Unit
copy-bytes-to-dma b i dst n =
  if i >= n then ()
  else if i < bytes-len b then do
    _ <- raw-store-u8 (wrapping-add-i64 dst (nat-to-i64 i)) (bytes-get-u8 b i)
    copy-bytes-to-dma b (i + 1) dst n
  else ()

fill-byte: I64 -> U32 -> U32 -> U8 -> [MVar] Unit
fill-byte base off n ch =
  if eq-u32 n 0 then ()
  else do
    _ <- raw-store-u8 (wrapping-add-i64 base (u32-to-i64 off)) ch
    fill-byte base (wrapping-add-u32 off 1) (wrapping-sub-u32 n 1) ch

-- Reference sequential oracle using single-command `resp-parse-command`
oracle-loop: I64 -> U32 -> U32 -> U32 -> I64 -> U32 -> I64 -> U32 -> U32 -> U32 -> U32 -> [MVar] RespBatchResult
oracle-loop rx pos rx-end buf-id cmds max-cmds args max-total-args max-per-cmd parsed tot-args =
  if ge-u32 pos rx-end || ge-u32 parsed max-cmds then
    RespBatchResult resp-ok 0 0 parsed pos tot-args
  else
    let rem-args = saturating-sub-u32 max-total-args tot-args in
    if eq-u32 rem-args 0 then
      if gt-u32 parsed 0 then RespBatchResult resp-ok 0 0 parsed pos tot-args
      else RespBatchResult resp-err-too-many-args 0 0 0 pos 0
    else do
      let eff = if lt-u32 rem-args max-per-cmd then rem-args else max-per-cmd
      cv <- resp-parse-command rx pos rx-end buf-id args tot-args eff
      if eq-u8 cv.rc-status resp-ok then do
          _ <- resp-store-cmd cmds parsed cv
          oracle-loop rx (wrapping-add-u32 pos cv.rc-consumed) rx-end buf-id cmds max-cmds args max-total-args max-per-cmd (wrapping-add-u32 parsed 1) (wrapping-add-u32 tot-args cv.rc-argc)
        else if eq-u8 cv.rc-status resp-need-more then
          RespBatchResult resp-need-more 0 0 parsed pos tot-args
        else if eq-u8 cv.rc-status resp-err-too-many-args && gt-u32 parsed 0 && lt-u32 rem-args max-per-cmd then
          RespBatchResult resp-ok 0 0 parsed pos tot-args
        else
          RespBatchResult cv.rc-status 0 0 parsed pos tot-args

eq-cmds: I64 -> I64 -> U32 -> U32 -> [MVar] Bool
eq-cmds a b i n =
  if ge-u32 i n then True
  else do
    ca <- resp-load-cmd a i
    cb <- resp-load-cmd b i
    if eq-u8 ca.rc-status cb.rc-status
       && eq-u8 ca.rc-cmd cb.rc-cmd
       && eq-u8 ca.rc-is-inline cb.rc-is-inline
       && eq-u32 ca.rc-argc cb.rc-argc
       && eq-u32 ca.rc-arg-offset cb.rc-arg-offset
       && eq-u32 ca.rc-consumed cb.rc-consumed
       && eq-u32 ca.rc-buf-id cb.rc-buf-id then
      eq-cmds a b (wrapping-add-u32 i 1) n
      else False

eq-args: I64 -> I64 -> U32 -> U32 -> [MVar] Bool
eq-args a b i n =
  if ge-u32 i n then True
  else
    if byte-span-eq (resp-load-arg a i) (resp-load-arg b i) then
      eq-args a b (wrapping-add-u32 i 1) n
    else False

-- Compare `resp-extract-pipeline-batch` slot-for-slot against sequential oracle
diff-batch: I64 -> U32 -> U32 -> U32 -> I64 -> I64 -> I64 -> I64 -> U32 -> U32 -> U32 -> [MVar] Bool
diff-batch rx rx-off rx-end buf-id cmds-a cmds-b args-a args-b max-cmds max-total-args max-per-cmd = do
  _z0 <- fill-byte cmds-a 0 2048 0xAA
  _z1 <- fill-byte cmds-b 0 2048 0x55
  _z2 <- fill-byte args-a 0 4096 0xAA
  _z3 <- fill-byte args-b 0 4096 0x55
  got <- resp-extract-pipeline-batch rx rx-off rx-end buf-id cmds-a max-cmds args-a max-total-args max-per-cmd
  raw-ref <- oracle-loop rx rx-off rx-end buf-id cmds-b max-cmds args-b max-total-args max-per-cmd 0 0
  let ref-cons = wrapping-sub-u32 raw-ref.rb-bytes-consumed rx-off
  eq-u8 got.rb-status raw-ref.rb-status
    && eq-u32 got.rb-parsed-count raw-ref.rb-parsed-count
    && eq-u32 got.rb-bytes-consumed ref-cons
    && eq-u32 got.rb-total-args raw-ref.rb-total-args
    && eq-cmds cmds-a cmds-b 0 got.rb-parsed-count
    && eq-args args-a args-b 0 got.rb-total-args

append-str: I64 -> U32 -> String -> [MVar] U32
append-str buf pos s = do
  n <- copy-str-to-dma s (wrapping-add-i64 buf (u32-to-i64 pos))
  wrapping-add-u32 pos n

build-pipe16-mixed: I64 -> U32 -> U32 -> U32 -> [MVar] U32
build-pipe16-mixed buf pos i total =
  if ge-u32 i total then pos
  else do
    let wire = if eq-u32 (rem-u32 i 4) 0 then "*2\r\n$3\r\nGET\r\n$12\r\nkey:00000001\r\n" else if eq-u32 (rem-u32 i 4) 1 then "*3\r\n$3\r\nSET\r\n$12\r\nkey:00000001\r\n$16\r\nval:000000000001\r\n" else if eq-u32 (rem-u32 i 4) 2 then "*2\r\n$3\r\ndel\r\n$1\r\nx\r\n" else "*2\r\n$3\r\nTTL\r\n$9\r\n123456789\r\n"
    p1 <- append-str buf pos wire
    build-pipe16-mixed buf p1 (wrapping-add-u32 i 1) total

check-enc-len: I64 -> I64 -> U32 -> [MVar] Bool
check-enc-len tx scratch len = do
  _f <- fill-byte scratch 0 len 0x5A
  exact-end <- resp-write-bulk-raw tx 0 4096 scratch len
  rv <- resp-parse-value tx 0 exact-end 2
  let ok-exact = eq-u8 rv.rv-status resp-ok && eq-u8 rv.rv-kind resp-kind-bulk-string && eq-u32 rv.rv-data-len len && eq-u32 rv.rv-consumed exact-end
  -- Exact-fit capacity must succeed; 1 byte short must fail with `cap + 1`
  fit-end <- resp-write-bulk-raw tx 0 exact-end scratch len
  let short-cap = wrapping-sub-u32 exact-end 1
  ovf-end <- resp-write-bulk-raw tx 0 short-cap scratch len
  -- Bulk error with same length
  err-end <- resp-write-bulk-error tx 0 4096 scratch len
  rve <- resp-parse-value tx 0 err-end 2
  let ok-err = eq-u8 rve.rv-status resp-ok && eq-u8 rve.rv-kind resp-kind-bulk-error && eq-u32 rve.rv-data-len len && eq-u32 rve.rv-consumed err-end
  ok-exact && eq-u32 fit-end exact-end && gt-u32 ovf-end short-cap && ok-err

main: [IO, MVar] Int
main = do
  dma <- engine-dma-alloc 32768 4096
  if eq-u64 dma 0 then 99
    else do
      let rx = wrapping-u64-to-i64 dma
      let cmds-a = wrapping-add-i64 rx 8192
      let cmds-b = wrapping-add-i64 rx 10240
      let args-a = wrapping-add-i64 rx 12288
      let args-b = wrapping-add-i64 rx 16384
      let tx = wrapping-add-i64 rx 20480
      let scratch = wrapping-add-i64 rx 26624

      -- 1. Adversarial false-boundary injection inside a binary bulk payload spanning midpoint
      let fake = "*2\r\n$3\r\nGET\r\n$12\r\nkey:00000001\r\n"
      p0 <- append-str rx 0 "*2\r\n$3\r\nGET\r\n$12\r\nkey:00000000\r\n"
      p1 <- append-str rx p0 "*3\r\n$3\r\nSET\r\n$4\r\nevil\r\n$160\r\n"
      p2 <- append-str rx p1 fake
      p3 <- append-str rx p2 fake
      p4 <- append-str rx p3 fake
      p5 <- append-str rx p4 fake
      p6 <- append-str rx p5 fake
      p7 <- append-str rx p6 "\r\n*2\r\n$3\r\nGET\r\n$12\r\nkey:99999999\r\n*3\r\n$3\r\nSET\r\n$12\r\nkey:88888888\r\n$16\r\nval:000000000002\r\n"
      ok1 <- diff-batch rx 0 p7 7 cmds-a cmds-b args-a args-b 32 128 16

      -- 2. Non-zero `rx-off = 17` + 16-cmd mixed 1/2-digit batch
      _junk <- fill-byte rx 0 17 0x2A
      end2 <- build-pipe16-mixed rx 17 0 16
      ok2a <- diff-batch rx 17 end2 3 cmds-a cmds-b args-a args-b 16 64 16
      ok2b <- diff-batch rx 17 end2 3 cmds-a cmds-b args-a args-b 64 256 16
      ok2c <- diff-batch rx 17 end2 3 cmds-a cmds-b args-a args-b 9 64 16
      ok2d <- diff-batch rx 17 end2 3 cmds-a cmds-b args-a args-b 15 64 16
      ok2e <- diff-batch rx 17 end2 3 cmds-a cmds-b args-a args-b 32 25 16

      -- 3. Mid-batch truncation in Stream B half (`RespNeedMore`) + mid-batch bare LF (`RespErrBareLf`)
      ok3a <- diff-batch rx 17 (wrapping-sub-u32 end2 5) 4 cmds-a cmds-b args-a args-b 64 256 16
      _bad-lf <- raw-store-u8 (wrapping-add-i64 rx (u32-to-i64 (wrapping-sub-u32 end2 2))) 10
      ok3b <- diff-batch rx 17 end2 4 cmds-a cmds-b args-a args-b 64 256 16

      -- 4. Mixed argc=1 (`PING`), argc=2, argc=3, argc=5 (`MSET`), 3-digit & 4-digit bulks, inline cmd
      m0 <- append-str rx 0 "*2\r\n$3\r\nGET\r\n$12\r\nkey:00000001\r\n*1\r\n$4\r\nPING\r\n*3\r\n$3\r\nSET\r\n$0\r\n\r\n$10\r\n0123456789\r\n"
      m1 <- append-str rx m0 "*5\r\n$4\r\nMSET\r\n$1\r\na\r\n$1\r\n1\r\n$1\r\nb\r\n$1\r\n2\r\n*2\r\n$3\r\nGET\r\n$12\r\nkey:00000002\r\n"
      m2 <- append-str rx m1 "*2\r\n$3\r\nGET\r\n$12\r\nkey:00000003\r\n*3\r\n$3\r\nSET\r\n$12\r\nkey:00000004\r\n$16\r\nval:000000000004\r\nPING\r\n"
      ok4 <- diff-batch rx 0 m2 9 cmds-a cmds-b args-a args-b 64 256 16

      -- 5. SWAR non-digit edge characters (`0x3A` ':', `0x3F` '?', `0x2F` '/') must be rejected
      e0 <- copy-str-to-dma "*2\r\n$3\r\nGET\r\n$1:\r\n1234567890\r\n" rx
      e1 <- copy-str-to-dma "*2\r\n$3\r\nGET\r\n$1?\r\n1234567890\r\n" (wrapping-add-i64 rx 64)
      e2 <- copy-str-to-dma "*2\r\n$3\r\nGET\r\n$:\r\n1234567890\r\n" (wrapping-add-i64 rx 128)
      c50 <- resp-parse-command rx 0 e0 0 args-a 0 16
      c51 <- resp-parse-command rx 64 (wrapping-add-u32 64 e1) 0 args-a 0 16
      c52 <- resp-parse-command rx 128 (wrapping-add-u32 128 e2) 0 args-a 0 16
      let ok5 = eq-u8 c50.rc-status resp-err-bad-int && eq-u8 c51.rc-status resp-err-bad-int && eq-u8 c52.rc-status resp-err-bad-int

      -- 6. Coalesced bulk encoder boundary lengths (0,1,2,3,4,7,8,9,10,15,16,17,32,99,100,1000)
      ok6 <- (
        check-enc-len tx scratch 0
          && check-enc-len tx scratch 1
          && check-enc-len tx scratch 2
          && check-enc-len tx scratch 3
          && check-enc-len tx scratch 4
          && check-enc-len tx scratch 7
          && check-enc-len tx scratch 8
          && check-enc-len tx scratch 9
          && check-enc-len tx scratch 10
          && check-enc-len tx scratch 15
          && check-enc-len tx scratch 16
          && check-enc-len tx scratch 17
          && check-enc-len tx scratch 32
          && check-enc-len tx scratch 99
          && check-enc-len tx scratch 100
          && check-enc-len tx scratch 1000)

      _ <- engine-dma-free dma 32768
      if not ok1 then 1
        else if not (ok2a && ok2b && ok2c && ok2d && ok2e) then 2
        else if not (ok3a && ok3b) then 3
        else if not ok4 then 4
        else if not ok5 then 5
        else if not ok6 then 6
        else 0
"##;
    build_and_run_leak_checked("swar-dual-diff", src, 0);
}
