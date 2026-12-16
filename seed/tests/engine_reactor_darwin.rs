//! Live macOS integration tests for `Engine.Reactor.Darwin`:
//! - Stdlib package manifest registration, canonical documentation, and interface checks
//! - Live macOS loopback TCP echo test exchanging 1,000 ping-pong messages over
//!   `darwin-tcp-listen-reuseport` + `darwin-tcp-connect-nonblock` + `darwin-reactor-poll`
//!   + `darwin-writev-dma` scatter-gather + `darwin-recv-dma`, asserting exact payload
//!   integrity, **0 heap allocations** and **0 atomic RC ops** in the steady-state loop
//!   (`engine-thread-alloc-count () == 0`), and `CINCH_RC_DEBUG=1 CINCH_LEAK_CHECK=1` (`leaked=0`)
//! - Live macOS UDP `SO_REUSEPORT` loopback datagram round-trip test (including shared-port
//!   `SO_REUSEPORT` bind and zero-alloc DMA `sendto`/`recvfrom`)
//! - Live macOS `F_NOCACHE` direct disk `pwrite` + `fsync` + `pread` + zero-copy `sendfile`
//!   loopback file transfer test, plus `ReactorOps` / `ClockOps` capability bridge check.
//!
//! Routed through `common::drive_with_profile` / `common::build_executable` so the exact same
//! suite runs against both the Rust seed and the Stage 3 self-hosted compiler.

mod common;

use cinch::check::StageMode;
use cinch::core::TargetProfile;
use cinch::driver::{Mode, Package};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const ENGINE_REACTOR_DARWIN: &str = include_str!("../../packages/stdlib/engine/reactor/darwin.cinch");
const STDLIB_PKG: &str = include_str!("../../packages/stdlib/package.toml");

fn fresh_dir(tag: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "cinch-engine-reactor-darwin-{tag}-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[cfg(target_os = "macos")]
fn build_and_run_leak_checked(tag: &str, src: &str, expected_code: i32) {
    let dir = fresh_dir(tag);
    std::fs::write(dir.join("Main.cinch"), src).expect("write Main.cinch");
    let exe = common::build_executable(&dir, "Main.cinch", &format!("reactor-darwin-{tag}"))
        .unwrap_or_else(|e| panic!("{tag}: build failed:\n{e}"));

    let out = Command::new(&exe)
        .env("CINCH_RC_DEBUG", "1")
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_HEAP_LIMIT", "64M")
        .output()
        .expect("run built binary");
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(
        out.status.code(),
        Some(expected_code),
        "{tag}: expected exit {expected_code}, got {:?}\nstdout:\n{stdout}\nstderr:\n{stderr}",
        out.status.code()
    );
    assert!(
        stderr.contains("cinch-leak: live=0 immortal=0 leaked=0"),
        "{tag}: expected clean leak report (`leaked=0`), got stderr:\n{stderr}"
    );
}

#[test]
fn engine_reactor_darwin_registered_documented_and_checks() {
    let pkg = Package::parse(STDLIB_PKG).expect("parse packages/stdlib/package.toml");
    let entry = pkg
        .modules
        .iter()
        .find(|m| m.name == "Engine.Reactor.Darwin")
        .expect("Engine.Reactor.Darwin listed in packages/stdlib/package.toml modules");
    assert_eq!(entry.path, "Engine/Reactor/Darwin.cinch");

    common::assert_documented("Engine.Reactor.Darwin", ENGINE_REACTOR_DARWIN);

    let dir = fresh_dir("check-iface");
    std::fs::write(
        dir.join("Main.cinch"),
        "import engine/reactor/darwin\nmain: Int\nmain = 0\n",
    )
    .expect("write Main.cinch");
    common::drive_with_profile(
        Mode::Check,
        StageMode::Refresh,
        &dir,
        "Main.cinch",
        None,
        &TargetProfile::native(),
    )
    .expect("Engine.Reactor.Darwin typechecks cleanly");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(target_os = "macos")]
#[test]
fn darwin_live_tcp_1000_ping_pong_writev_zero_alloc_and_zero_leak() {
    let src = r#"
import data/bool
import data/machine
import data/result
import engine/types
import engine/reactor/darwin
import prim/atomic
import prim/sys/io/darwin

-- | Non-blocking exact read of `want` bytes from `fd` into `buf + got`,
-- polling `rx` with `darwin-reactor-poll` whenever `EAGAIN` is encountered.
-- Zero heap allocations and zero atomic RC ops.
recv-exact: DarwinReactor -> Fd -> I64 -> I64 -> U32 -> U32 -> U32 -> [IO, MVar] I32
recv-exact rx fd buf cqe-buf got want budget =
  if ge-u32 got want then wrapping-u32-to-i32 got
  else if eq-u32 budget 0 then -60
  else do
    let rem = wrapping-sub-u32 want got
    nr <- darwin-recv-dma fd (wrapping-add-i64 buf (u32-to-i64 got)) rem
    if gt-i32 nr 0 then
      recv-exact rx fd buf cqe-buf (wrapping-add-u32 got (wrapping-i32-to-u32 nr)) want budget
      else if eq-i32 nr 0 then
        0
      else if eq-i32 nr -35 || eq-i32 nr -4 then do
        _ <- darwin-reactor-poll rx 100000000 cqe-buf 16
        recv-exact rx fd buf cqe-buf got want (wrapping-sub-u32 budget 1)
      else
        nr

-- | Write a 2-segment scatter-gather 64-byte frame (8B seq header + 56B body)
-- using `darwin-writev-dma`, handling `EAGAIN` via `darwin-reactor-poll`.
-- Zero heap allocations.
writev-frame: DarwinReactor -> Fd -> I64 -> I64 -> I64 -> I64 -> U32 -> [IO, MVar] I32
writev-frame rx fd hdr-buf body-buf iov-buf cqe-buf budget =
  if eq-u32 budget 0 then -60
  else do
    _ <- darwin-iovec-write iov-buf 0 hdr-buf 8
    _ <- darwin-iovec-write iov-buf 1 body-buf 56
    nw <- darwin-writev-dma fd iov-buf 2
    if eq-i32 nw 64 then 64
      else if gt-i32 nw 0 then do
        -- Finish rare partial write over loopback directly from contiguous scratch
        _ <- darwin-reactor-poll rx 10000000 cqe-buf 16
        nw
      else if eq-i32 nw -35 || eq-i32 nw -4 then do
        _ <- darwin-reactor-poll rx 100000000 cqe-buf 16
        writev-frame rx fd hdr-buf body-buf iov-buf cqe-buf (wrapping-sub-u32 budget 1)
      else
        nw

-- | Fill 56-byte body (7 x U64 words) at `body-buf` with sequence-derived pattern.
fill-body: I64 -> U64 -> U32 -> [MVar] Unit
fill-body body-buf seq idx =
  if ge-u32 idx 7 then ()
  else do
    let w = bit-xor-u64 (wrapping-mul-u64 (wrapping-add-u64 seq (u32-to-u64 idx)) 0x9E3779B97F4A7C15) 0xA5A55A5A12345678
    _ <- raw-store-u64 (wrapping-add-i64 body-buf (wrapping-shl-i64 (u32-to-i64 idx) 3)) w
    fill-body body-buf seq (wrapping-add-u32 idx 1)

-- | Verify a 64-byte received frame at `rx-buf` matches `(seq, body-pattern(seq))`.
verify-frame: I64 -> U64 -> U32 -> [MVar] Bool
verify-frame rx-buf seq idx =
  if eq-u32 idx 0 then
    if ne-u64 (raw-load-u64 rx-buf) seq then eq-u32 0 1
    else verify-frame rx-buf seq 1
  else if ge-u32 idx 8 then
    eq-u32 0 0
  else do
    let word-i = wrapping-sub-u32 idx 1
    let expect = bit-xor-u64 (wrapping-mul-u64 (wrapping-add-u64 seq (u32-to-u64 word-i)) 0x9E3779B97F4A7C15) 0xA5A55A5A12345678
    got <- raw-load-u64 (wrapping-add-i64 rx-buf (wrapping-shl-i64 (u32-to-i64 idx) 3))
    if ne-u64 got expect then eq-u32 0 1
      else verify-frame rx-buf seq (wrapping-add-u32 idx 1)

-- | Wait for listener acceptance over kqueue, returning `fd-invalid ()` on timeout/error.
accept-loop: DarwinReactor -> Fd -> I64 -> U32 -> [IO, MVar] Fd
accept-loop rx lfd cqe-buf budget =
  if eq-u32 budget 0 then fd-invalid ()
  else
    case darwin-tcp-accept-nonblock lfd of
      Ok cfd -> cfd
      Err IoAgain -> do
        _ <- darwin-reactor-poll rx 100000000 cqe-buf 16
        accept-loop rx lfd cqe-buf (wrapping-sub-u32 budget 1)
      Err _ -> fd-invalid ()

-- | Steady-state 1,000 ping-pong echo loop:
--   1. Client sends 64B frame via 2-iovec `darwin-writev-dma`
--   2. Server polls `kqueue` + receives 64B via `darwin-recv-dma`, verifies, and echoes via `darwin-writev-dma`
--   3. Client polls `kqueue` + receives 64B via `darwin-recv-dma`, verifies exact payload
-- Must perform 0 heap allocations and 0 atomic RC ops across all 1,000 iterations!
ping-pong-loop: DarwinReactor -> Fd -> Fd -> I64 -> U64 -> U64 -> [IO, MVar] I32
ping-pong-loop rx cli srv slab iter limit =
  if ge-u64 iter limit then 0
  else do
    -- DMA slab layout (4096 bytes):
    --   +0   : client hdr (8B)
    --   +64  : client body (56B)
    --   +128 : client iov[2] (32B)
    --   +256 : server rx buf (64B)
    --   +384 : server iov[2] (32B)
    --   +512 : client rx buf (64B)
    --   +1024: CQE output array (16 * 16B = 256B)
    let cli-hdr = slab
    let cli-body = wrapping-add-i64 slab 64
    let cli-iov = wrapping-add-i64 slab 128
    let srv-rx = wrapping-add-i64 slab 256
    let srv-iov = wrapping-add-i64 slab 384
    let cli-rx = wrapping-add-i64 slab 512
    let cqe-buf = wrapping-add-i64 slab 1024
    _ <- raw-store-u64 cli-hdr iter
    _ <- fill-body cli-body iter 0
    -- Client -> Server scatter-gather writev
    nw1 <- writev-frame rx cli cli-hdr cli-body cli-iov cqe-buf 64
    if ne-i32 nw1 64 then 101
      else do
        -- Poll kqueue for server readability & receive exact 64B
        nr1 <- recv-exact rx srv srv-rx cqe-buf 0 64 64
        if ne-i32 nr1 64 then 102
          else if not (verify-frame srv-rx iter 0) then 103
          else do
            -- Server -> Client scatter-gather echo writev (8B hdr + 56B body from srv-rx)
            nw2 <- writev-frame rx srv srv-rx (wrapping-add-i64 srv-rx 8) srv-iov cqe-buf 64
            if ne-i32 nw2 64 then 104
              else do
                -- Poll kqueue for client readability & receive exact 64B echo
                nr2 <- recv-exact rx cli cli-rx cqe-buf 0 64 64
                if ne-i32 nr2 64 then 105
                  else if not (verify-frame cli-rx iter 0) then 106
                  else
                    ping-pong-loop rx cli srv slab (wrapping-add-u64 iter 1) limit

main: [IO, MVar] Int
main =
  case darwin-reactor-new 256 of
    Err _ -> 1
    Ok rx -> do
      slab-u64 <- engine-dma-alloc 4096 4096
      case eq-u64 slab-u64 0 of
        True -> do
          _ <- darwin-reactor-destroy rx
          2
        False ->
          let slab = wrapping-u64-to-i64 slab-u64 in
          let cqe-buf = wrapping-add-i64 slab 1024 in
          case darwin-tcp-listen-reuseport 0 128 of
            Err _ -> do
              _ <- engine-dma-free slab-u64 4096
              _ <- darwin-reactor-destroy rx
              3
            Ok (lfd, port) -> do
              let tok-lis = io-token-pack op-code-accept 1 1
              let tok-srv = io-token-pack op-code-recv 1 2
              let tok-cli = io-token-pack op-code-recv 1 3
              _ <- darwin-reactor-arm-read rx lfd tok-lis
              case darwin-tcp-connect-nonblock ipv4-loopback port of
                Err _ -> do
                  _ <- darwin-close-fd lfd
                  _ <- engine-dma-free slab-u64 4096
                  _ <- darwin-reactor-destroy rx
                  4
                Ok cli -> do
                  -- Flush listener arm & wait for incoming connection
                  _ <- darwin-reactor-poll rx 500000000 cqe-buf 16
                  srv <- accept-loop rx lfd cqe-buf 64
                  case fd-is-valid srv of
                    False -> do
                      _ <- darwin-close-fd cli
                      _ <- darwin-close-fd lfd
                      _ <- engine-dma-free slab-u64 4096
                      _ <- darwin-reactor-destroy rx
                      5
                    True -> do
                      -- Arm server & client sockets for edge-triggered EVFILT_READ and flush
                      _ <- darwin-reactor-arm-read rx srv tok-srv
                      _ <- darwin-reactor-arm-read rx cli tok-cli
                      _ <- darwin-reactor-poll rx 0 cqe-buf 16
                      t0 <- darwin-reactor-now-ns rx
                      -- Reset thread allocation & atomic RC counters right before steady-state 1,000 ping-pong loop!
                      _ <- engine-thread-counters-reset ()
                      loop-rc <- ping-pong-loop rx cli srv slab 0 1000
                      allocs <- engine-thread-alloc-count ()
                      atomic-rcs <- engine-thread-atomic-rc-count ()
                      t1 <- darwin-reactor-now-ns rx
                      -- Test disarming both fds (only READ was armed, so WRITE EV_DELETE gets ENOENT which must be suppressed!)
                      dis1 <- darwin-reactor-disarm rx srv
                      dis2 <- darwin-reactor-disarm rx cli
                      dis-nev <- darwin-reactor-poll rx 0 cqe-buf 16
                      _ <- darwin-close-fd srv
                      _ <- darwin-close-fd cli
                      _ <- darwin-close-fd lfd
                      _ <- engine-dma-free slab-u64 4096
                      _ <- darwin-reactor-destroy rx
                      if ne-i32 loop-rc 0 then int-from-i64 (i32-to-i64 loop-rc)
                        else if ne-u64 allocs 0 then 20
                        else if ne-u64 atomic-rcs 0 then 21
                        else if lt-u64 t1 t0 || eq-u64 t1 0 then 22
                        else if not dis1 || not dis2 || ne-i32 dis-nev 0 then 23
                        else 0
"#;

    build_and_run_leak_checked("tcp-1000-ping-pong", src, 0);
}

#[cfg(target_os = "macos")]
#[test]
fn darwin_live_udp_reuseport_loopback_roundtrip() {
    let src = r#"
import data/bool
import data/machine
import data/result
import engine/types
import engine/reactor/darwin
import prim/atomic

-- | Receive one UDP datagram on `fd`, polling kqueue on `EAGAIN`. Zero allocs.
udp-recv-wait: DarwinReactor -> Fd -> I64 -> U32 -> I64 -> I64 -> I64 -> U32 -> [IO, MVar] I32
udp-recv-wait rx fd buf len src-addr src-len-addr cqe-buf budget =
  if eq-u32 budget 0 then -60
  else do
    nr <- darwin-udp-recvfrom-dma fd buf len src-addr src-len-addr
    if gt-i32 nr 0 then nr
      else if eq-i32 nr -35 || eq-i32 nr -4 then do
        _ <- darwin-reactor-poll rx 100000000 cqe-buf 16
        udp-recv-wait rx fd buf len src-addr src-len-addr cqe-buf (wrapping-sub-u32 budget 1)
      else nr

-- | Run `limit` UDP loopback ping-pong exchanges with zero heap allocations.
udp-loop: DarwinReactor -> Fd -> Fd -> U16 -> U16 -> I64 -> U64 -> U64 -> [IO, MVar] I32
udp-loop rx fd-a fd-b port-a port-b slab iter limit =
  if ge-u64 iter limit then 0
  else do
    -- Slab layout:
    --   +0   : tx payload (32B)
    --   +64  : rx payload (32B)
    --   +128 : dst-b sockaddr_in (16B)
    --   +160 : dst-a sockaddr_in (16B)
    --   +192 : src sockaddr_in (16B)
    --   +224 : src-len (4B)
    --   +512 : cqe-buf (256B)
    let tx-buf = slab
    let rx-buf = wrapping-add-i64 slab 64
    let dst-b = wrapping-add-i64 slab 128
    let dst-a = wrapping-add-i64 slab 160
    let src-sa = wrapping-add-i64 slab 192
    let src-len = wrapping-add-i64 slab 224
    let cqe-buf = wrapping-add-i64 slab 512
    let tag = bit-xor-u64 (wrapping-mul-u64 iter 0x517CC1B727220A95) 0xDEADBEEFCAFEBABE
    _ <- raw-store-u64 tx-buf iter
    _ <- raw-store-u64 (wrapping-add-i64 tx-buf 8) tag
    _ <- raw-store-u64 (wrapping-add-i64 tx-buf 16) (wrapping-add-u64 iter 77)
    _ <- raw-store-u64 (wrapping-add-i64 tx-buf 24) (bit-not-u64 tag)
    ns1 <- darwin-udp-sendto-dma fd-a tx-buf 32 dst-b
    if ne-i32 ns1 32 then 40
      else do
        nr1 <- udp-recv-wait rx fd-b rx-buf 32 src-sa src-len cqe-buf 64
        if ne-i32 nr1 32 then 41
          else if ne-u64 (raw-load-u64 rx-buf) iter || ne-u64 (raw-load-u64 (wrapping-add-i64 rx-buf 8)) tag then 42
          else if ne-u32 (darwin-sockaddr-read-ip-dma src-sa) ipv4-loopback || ne-u16 (darwin-sockaddr-read-port-dma src-sa) port-a then 43
          else do
            -- Echo back from B to A
            ns2 <- darwin-udp-sendto-dma fd-b rx-buf 32 dst-a
            if ne-i32 ns2 32 then 44
              else do
                nr2 <- udp-recv-wait rx fd-a rx-buf 32 src-sa src-len cqe-buf 64
                if ne-i32 nr2 32 then 45
                  else if ne-u64 (raw-load-u64 rx-buf) iter || ne-u64 (raw-load-u64 (wrapping-add-i64 rx-buf 24)) (bit-not-u64 tag) then 46
                  else if ne-u16 (darwin-sockaddr-read-port-dma src-sa) port-b then 47
                  else udp-loop rx fd-a fd-b port-a port-b slab (wrapping-add-u64 iter 1) limit

main: [IO, MVar] Int
main =
  case darwin-reactor-new 128 of
    Err _ -> 1
    Ok rx -> do
      slab-u64 <- engine-dma-alloc 4096 4096
      case eq-u64 slab-u64 0 of
        True -> do
          _ <- darwin-reactor-destroy rx
          2
        False ->
          let slab = wrapping-u64-to-i64 slab-u64 in
          let dst-b = wrapping-add-i64 slab 128 in
          let dst-a = wrapping-add-i64 slab 160 in
          let cqe-buf = wrapping-add-i64 slab 512 in
          case darwin-udp-bind-reuseport 0 of
            Err _ -> do
              _ <- engine-dma-free slab-u64 4096
              _ <- darwin-reactor-destroy rx
              3
            Ok (fd-a, port-a) ->
              case darwin-udp-bind-reuseport 0 of
                Err _ -> do
                  _ <- darwin-close-fd fd-a
                  _ <- engine-dma-free slab-u64 4096
                  _ <- darwin-reactor-destroy rx
                  4
                Ok (fd-b, port-b) ->
                  -- Verify SO_REUSEPORT allows a second UDP socket bound to the exact same port!
                  case darwin-udp-bind-reuseport port-a of
                    Err _ -> do
                      _ <- darwin-close-fd fd-b
                      _ <- darwin-close-fd fd-a
                      _ <- engine-dma-free slab-u64 4096
                      _ <- darwin-reactor-destroy rx
                      5
                    Ok (fd-reuse, port-reuse) -> do
                      _ <- darwin-close-fd fd-reuse
                      case ne-u16 port-reuse port-a of
                        True -> do
                          _ <- darwin-close-fd fd-b
                          _ <- darwin-close-fd fd-a
                          _ <- engine-dma-free slab-u64 4096
                          _ <- darwin-reactor-destroy rx
                          6
                        False -> do
                          _ <- darwin-sockaddr-write-dma dst-b ipv4-loopback port-b
                          _ <- darwin-sockaddr-write-dma dst-a ipv4-loopback port-a
                          _ <- darwin-reactor-arm-read rx fd-a (io-token-pack op-code-recv-msg 1 1)
                          _ <- darwin-reactor-arm-read rx fd-b (io-token-pack op-code-recv-msg 1 2)
                          _ <- darwin-reactor-poll rx 0 cqe-buf 16
                          _ <- engine-thread-counters-reset ()
                          rc <- udp-loop rx fd-a fd-b port-a port-b slab 0 64
                          allocs <- engine-thread-alloc-count ()
                          atomic-rcs <- engine-thread-atomic-rc-count ()
                          _ <- darwin-close-fd fd-b
                          _ <- darwin-close-fd fd-a
                          _ <- engine-dma-free slab-u64 4096
                          _ <- darwin-reactor-destroy rx
                          if ne-i32 rc 0 then int-from-i64 (i32-to-i64 rc)
                            else if ne-u64 allocs 0 then 20
                            else if ne-u64 atomic-rcs 0 then 21
                            else 0
"#;

    build_and_run_leak_checked("udp-reuseport-roundtrip", src, 0);
}

#[cfg(target_os = "macos")]
#[test]
fn darwin_live_f_nocache_direct_disk_sendfile_and_reactor_ops_bridge() {
    let tmp_dir = fresh_dir("direct-disk-file");
    let file_path = tmp_dir.join("cinch_f_nocache_test.bin");
    let path_escaped = file_path
        .to_string_lossy()
        .replace('\\', "\\\\")
        .replace('"', "\\\"");

    let src = r#"
import data/bool
import data/bytes
import data/machine
import data/option
import data/result
import data/string
import engine/types
import engine/mem/dma-pool
import engine/reactor/darwin
import prim/atomic
import prim/sys/io/darwin

-- | Fill `words` 64-bit words at `addr` with a deterministic page-unique pattern.
fill-words: I64 -> U64 -> U64 -> U64 -> [MVar] Unit
fill-words addr base-seed i words =
  if ge-u64 i words then ()
  else do
    let v = bit-xor-u64 (wrapping-mul-u64 (wrapping-add-u64 base-seed i) 0x9E3779B97F4A7C15) 0xF0E1D2C3B4A59687
    _ <- raw-store-u64 (wrapping-add-i64 addr (wrapping-shl-i64 (wrapping-u64-to-i64 i) 3)) v
    fill-words addr base-seed (wrapping-add-u64 i 1) words

-- | Verify `words` 64-bit words at `addr` match the deterministic pattern.
verify-words: I64 -> U64 -> U64 -> U64 -> [MVar] Bool
verify-words addr base-seed i words =
  if ge-u64 i words then eq-u32 0 0
  else do
    let expect = bit-xor-u64 (wrapping-mul-u64 (wrapping-add-u64 base-seed i) 0x9E3779B97F4A7C15) 0xF0E1D2C3B4A59687
    got <- raw-load-u64 (wrapping-add-i64 addr (wrapping-shl-i64 (wrapping-u64-to-i64 i) 3))
    if ne-u64 got expect then eq-u32 0 1
      else verify-words addr base-seed (wrapping-add-u64 i 1) words

accept-wait: DarwinReactor -> Fd -> I64 -> U32 -> [IO, MVar] Fd
accept-wait rx lfd cqe-buf budget =
  if eq-u32 budget 0 then fd-invalid ()
  else
    case darwin-tcp-accept-nonblock lfd of
      Ok cfd -> cfd
      Err IoAgain -> do
        _ <- darwin-reactor-poll rx 100000000 cqe-buf 16
        accept-wait rx lfd cqe-buf (wrapping-sub-u32 budget 1)
      Err _ -> fd-invalid ()

-- | Drive non-blocking `darwin-sendfile-fd` AND peer `darwin-recv-dma` concurrently
-- in one thread over loopback until all `total` bytes are sent and received.
sendfile-and-recv: DarwinReactor -> Fd -> Fd -> Fd -> I64 -> I64 -> U64 -> U64 -> U64 -> U32 -> [IO, MVar] I32
sendfile-and-recv rx file-fd tx-sock rx-sock rx-buf cqe-buf sent recvd total budget =
  if ge-u64 recvd total then 0
  else if eq-u32 budget 0 then 70
  else do
    -- Push next chunk via sendfile if not yet done sending
    next-sent <- case lt-u64 sent total of
      False -> sent
      True -> do
        let rem = wrapping-sub-u64 total sent
        s <- darwin-sendfile-fd file-fd tx-sock sent rem
        if lt-i64 0 s then wrapping-add-u64 sent (wrapping-i64-to-u64 s) else sent
    -- Drain available bytes on receiver socket
    let rx-rem = wrapping-u64-to-u32 (wrapping-sub-u64 total recvd)
    nr <- darwin-recv-dma rx-sock (wrapping-add-i64 rx-buf (wrapping-u64-to-i64 recvd)) rx-rem
    let next-recvd = (if gt-i32 nr 0 then wrapping-add-u64 recvd (u32-to-u64 (wrapping-i32-to-u32 nr)) else recvd)
    if ge-u64 next-recvd total then 0
      else do
        _ <- darwin-reactor-poll rx 50000000 cqe-buf 16
        sendfile-and-recv rx file-fd tx-sock rx-sock rx-buf cqe-buf next-sent next-recvd total (wrapping-sub-u32 budget 1)

-- | Generic capability-based check using `Engine.Types.ReactorOps` & `ClockOps`.
cap-smoke: forall (r: Region). (rx: ReactorOps r, clk: ClockOps r) => Fd -> Fd -> I64 -> I64 -> [IO r, Mut r] Bool
cap-smoke tx-fd rx-fd tx-addr rx-addr = do
  t0 <- engine-clock-mono-ns ()
  w0 <- engine-clock-wall-ns ()
  let tok-r = io-token-pack op-code-recv 1 10
  let tok-s = io-token-pack op-code-send 1 11
  _ <- engine-reactor-submit (IoSqe op-code-recv 0 0 rx-fd.fd-raw (wrapping-i64-to-u64 rx-addr) 64 0 0 tok-r.io-token-raw)
  _ <- engine-reactor-submit (IoSqe op-code-send 0 0 tx-fd.fd-raw (wrapping-i64-to-u64 tx-addr) 64 0 0 tok-s.io-token-raw)
  _ <- engine-reactor-flush ()
  _ <- engine-reactor-wait (time-ns-of 100000000)
  c1 <- engine-reactor-pop-cqe ()
  _ <- if eq-u32 (engine-reactor-cqe-count ()) 0 then engine-reactor-wait (time-ns-of 100000000) else 0
  c2 <- engine-reactor-pop-cqe ()
  t1 <- engine-clock-mono-ns ()
  _ <- engine-reactor-close ()
  eq-i32 c1.cqe-res 64 && eq-i32 c2.cqe-res 64 && time-ns-le t0 t1 && gt-u64 (time-ns-value w0) 0

test-cap-bridge: forall (r: Region). DarwinReactor -> Fd -> Fd -> I64 -> I64 -> [IO r, Mut r] Bool
test-cap-bridge rx tx-fd rx-fd tx-addr rx-addr = do
  rx-ops <- darwin-reactor-ops rx
  with-reactor-ops rx-ops (\() ->
    with-clock-ops darwin-clock-ops (\() ->
      cap-smoke tx-fd rx-fd tx-addr rx-addr))

main: forall (r: Region). [IO, IO r, MVar, Mut r] Int
main =
  -- 1. Open file with F_NOCACHE (`darwin-open-direct`) and use 4 KiB-aligned DmaPool buffers
  let path = string-to-bytes "__DIRECT_FILE_PATH__" in
  let open-flags = wrapping-i64-to-i32 (bit-or-i64 (bit-or-i64 o-rdwr o-creat) o-trunc) in
  case darwin-open-direct path open-flags of
    Err _ -> 1
    Ok file-fd ->
      case dma-pool-new 16384 2 of
        None -> do
          _ <- darwin-close-fd file-fd
          2
        Some pool -> do
          tx-addr <- dma-pool-buf-addr pool 0
          rx-addr <- dma-pool-buf-addr pool 1
          -- Write 16 KiB (2048 x U64 words) via pwrite + fsync
          _ <- fill-words tx-addr 42 0 2048
          nw <- darwin-pwrite-dma file-fd tx-addr 16384 0
          case ne-i32 nw 16384 of
            True -> do
              _ <- dma-pool-destroy pool
              _ <- darwin-close-fd file-fd
              3
            False -> do
              fs-err <- darwin-fsync-fd file-fd
              case io-error-is-ok fs-err of
                False -> do
                  _ <- dma-pool-destroy pool
                  _ <- darwin-close-fd file-fd
                  4
                True -> do
                  -- Read back 16 KiB via pread and verify every 64-bit word
                  nr <- darwin-pread-dma file-fd rx-addr 16384 0
                  vw0 <- verify-words rx-addr 42 0 2048
                  case ne-i32 nr 16384 || not vw0 of
                    True -> do
                      _ <- dma-pool-destroy pool
                      _ <- darwin-close-fd file-fd
                      5
                    False -> do
                      -- 2. Zero-copy `sendfile` of the 16 KiB file over live loopback TCP
                      _ <- fill-words rx-addr 0 0 2048
                      case darwin-reactor-new 128 of
                        Err _ -> do
                          _ <- dma-pool-destroy pool
                          _ <- darwin-close-fd file-fd
                          6
                        Ok rx -> do
                          cqe-slab <- engine-dma-alloc 4096 4096
                          let cqe-buf = wrapping-u64-to-i64 cqe-slab
                          case darwin-tcp-listen-reuseport 0 16 of
                            Err _ -> do
                              _ <- engine-dma-free cqe-slab 4096
                              _ <- darwin-reactor-destroy rx
                              _ <- dma-pool-destroy pool
                              _ <- darwin-close-fd file-fd
                              7
                            Ok (lfd, port) -> do
                              _ <- darwin-reactor-arm-read rx lfd (io-token-pack op-code-accept 1 1)
                              case darwin-tcp-connect-nonblock ipv4-loopback port of
                                Err _ -> do
                                  _ <- darwin-close-fd lfd
                                  _ <- engine-dma-free cqe-slab 4096
                                  _ <- darwin-reactor-destroy rx
                                  _ <- dma-pool-destroy pool
                                  _ <- darwin-close-fd file-fd
                                  8
                                Ok cli -> do
                                  _ <- darwin-reactor-poll rx 500000000 cqe-buf 16
                                  srv <- accept-wait rx lfd cqe-buf 64
                                  case fd-is-valid srv of
                                    False -> do
                                      _ <- darwin-close-fd cli
                                      _ <- darwin-close-fd lfd
                                      _ <- engine-dma-free cqe-slab 4096
                                      _ <- darwin-reactor-destroy rx
                                      _ <- dma-pool-destroy pool
                                      _ <- darwin-close-fd file-fd
                                      9
                                    True -> do
                                      _ <- darwin-reactor-arm-read rx cli (io-token-pack op-code-recv 1 2)
                                      _ <- darwin-reactor-arm-write rx srv (io-token-pack op-code-send 1 3)
                                      _ <- darwin-reactor-poll rx 0 cqe-buf 16
                                      sf-rc <- sendfile-and-recv rx file-fd srv cli rx-addr cqe-buf 0 0 16384 128
                                      vw1 <- verify-words rx-addr 42 0 2048
                                      let sf-ok = eq-i32 sf-rc 0 && vw1
                                      -- 3. Verify `darwin-reactor-ops` + `darwin-clock-ops` capability bridge
                                      _ <- fill-words rx-addr 0 0 8
                                      cb-ok <- test-cap-bridge rx srv cli tx-addr rx-addr
                                      vw2 <- verify-words rx-addr 42 0 8
                                      let cap-ok = cb-ok && vw2
                                      -- 4. Verify standalone monotonic clock advances monotonically
                                      m0 <- darwin-clock-monotonic-ns ()
                                      m1 <- darwin-clock-monotonic-ns ()
                                      let clk-ok = gt-u64 m0 0 && le-u64 m0 m1
                                      _ <- darwin-close-fd srv
                                      _ <- darwin-close-fd cli
                                      _ <- darwin-close-fd lfd
                                      _ <- engine-dma-free cqe-slab 4096
                                      _ <- darwin-reactor-destroy rx
                                      _ <- dma-pool-destroy pool
                                      _ <- darwin-close-fd file-fd
                                      if not sf-ok then 10
                                        else if not cap-ok then 11
                                        else if not clk-ok then 12
                                        else 0
"#
    .replace("__DIRECT_FILE_PATH__", &path_escaped);

    build_and_run_leak_checked("f-nocache-sendfile-cap", &src, 0);
    let _ = std::fs::remove_dir_all(&tmp_dir);
}
