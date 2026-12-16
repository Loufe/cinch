//! Integration, #[no-alloc] Tier-1 dispatch audit, showcase example build & run,
//! live single-port multi-protocol loopback (HTTP/1.1 + Alt-Svc + Date +
//! WebSocket 101 + Static sendfile 200/304/206 + HTTP/2 H2C + gRPC + UDP
//! QUIC/HTTP/3 + RFC 9297 H3 Datagram + Tier-2 Net.Http.Compat), deterministic
//! Engine.Sim tick, and 25,000-cycle zero-allocation / zero-atomic-RC /
//! leak-checked tests for `Net.Http.Server` and `Net.Http.Compat`.
//!
//! Routed through `common::drive_with_profile_opts` / `common::check_interfaces`
//! so the exact same suite runs against both the Rust seed and Stage 3.

mod common;

use cinch::check::StageMode;
use cinch::core::TargetProfile;
use cinch::driver::{DriverOptions, Mode, Package};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const STDLIB_PKG: &str = include_str!("../../packages/stdlib/package.toml");

fn fresh_dir(tag: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "cinch-net-http-unified-{tag}-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn build_and_run_leak_checked(tag: &str, src: &str, expected_code: i32) -> (String, String) {
    let dir = fresh_dir(tag);
    std::fs::write(dir.join("Main.cinch"), src).expect("write Main.cinch");
    let exe = dir.join(format!("unified-{tag}"));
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
// 1. Manifest registration, #[no-alloc] Tier-1 server dispatch verification,
//    and `examples/http-world-record/Main.cinch` build + run verification
// =========================================================================

#[test]
fn net_http_unified_manifest_no_alloc_audit_and_world_record_example() {
    let pkg = Package::parse(STDLIB_PKG).expect("parse packages/stdlib/package.toml");
    for (name, rel_path) in [
        ("Net.Http.Server", "Net/Http/Server.cinch"),
        ("Net.Http.Compat", "Net/Http/Compat.cinch"),
    ] {
        let entry = pkg
            .modules
            .iter()
            .find(|m| m.name == name)
            .unwrap_or_else(|| panic!("{name} missing from packages/stdlib/package.toml modules"));
        assert_eq!(entry.path, rel_path);
    }

    // Compile-time #[no-alloc] audit across unified Tier-1 server dispatch APIs
    let dir = fresh_dir("no-alloc-audit");
    std::fs::write(
        dir.join("Main.cinch"),
        r#"
import data/bool
import data/machine
import engine/types
import net/http/router
import net/http/server
import net/http/types
import net/http/v2/conn
import net/http/v3/conn

#[no-alloc]
audit-unified-tier1-hot: HttpServer -> H2Conn -> H3Conn -> I64 -> I64 -> I64 -> I64 -> I64 -> [MVar] U32
audit-unified-tier1-hot srv h2 h3 conn-addr rx hdrs rv tx = do
  d1 <- http-server-detect-tcp-proto rx 24
  d2 <- http-server-detect-alpn rx 2
  d3 <- http-server-detect-h2-stream-proto hdrs rx 4
  _ <- http-server-refresh-clock srv 1795800000
  w1 <- http-server-dispatch-h1-dma srv conn-addr rx 0 64 hdrs rv tx 0 4096
  fr2 <- http-server-dispatch-h2-dma srv h2 rx 0 64 tx 0 4096
  w3 <- http-server-dispatch-h3-dma srv h3 0 rx 32 1 tx 0 4096
  st <- http-server-stats srv
  wrapping-add-u32 (u8-to-u32 d1)
    (wrapping-add-u32 (u8-to-u32 d2)
      (wrapping-add-u32 (u8-to-u32 d3)
        (wrapping-add-u32 w1
          (wrapping-add-u32 fr2.fr-tx-pos
            (wrapping-add-u32 w3 (wrapping-u64-to-u32 st.stats-h1-requests))))))

main: Int
main = 0
"#,
    )
    .expect("write Main.cinch");

    let ifaces = common::check_interfaces(&dir, "Main.cinch")
        .expect("Net.Http.Server #[no-alloc] Tier-1 audit must check cleanly");
    let main_iface = ifaces
        .iter()
        .find(|i| i.module == "Main")
        .expect("Main interface present");
    let entry = main_iface
        .assertions
        .iter()
        .find(|a| a.name == "audit-unified-tier1-hot")
        .expect("missing assertion for audit-unified-tier1-hot");
    assert!(
        entry.facts.iter().any(|f| f == "no-alloc"),
        "expected no-alloc fact on audit-unified-tier1-hot, got {:?}",
        entry.facts
    );
    let _ = std::fs::remove_dir_all(&dir);

    // Build and run `examples/http-world-record/Main.cinch` with leak check!
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let example_dir = manifest_dir
        .parent()
        .expect("repo root")
        .join("examples/http-world-record");
    assert!(
        example_dir.join("Main.cinch").is_file(),
        "examples/http-world-record/Main.cinch must exist"
    );

    let out_dir = fresh_dir("world-record-example");
    std::fs::copy(example_dir.join("Main.cinch"), out_dir.join("Main.cinch"))
        .expect("stage http-world-record Main.cinch into temp dir");
    let exe = out_dir.join("http-world-record");
    let opts = DriverOptions::default();
    common::drive_with_profile_opts(
        Mode::Build,
        StageMode::Refresh,
        &out_dir,
        "Main.cinch",
        Some(exe.clone()),
        &TargetProfile::native(),
        &opts,
    )
    .expect("examples/http-world-record/Main.cinch must compile cleanly");

    let run = Command::new(&exe)
        .env("CINCH_RC_DEBUG", "1")
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_HEAP_LIMIT", "128M")
        .output()
        .expect("run http-world-record showcase");
    let stdout = String::from_utf8_lossy(&run.stdout);
    let stderr = String::from_utf8_lossy(&run.stderr);
    let _ = std::fs::remove_dir_all(&out_dir);

    assert_eq!(
        run.status.code(),
        Some(0),
        "http-world-record exited with {:?}\nstdout:\n{stdout}\nstderr:\n{stderr}",
        run.status.code()
    );
    assert!(
        stdout.contains("ALL PROTOCOLS OK"),
        "expected ALL PROTOCOLS OK in stdout, got:\n{stdout}"
    );
    assert!(
        stderr.contains("cinch-leak: live=0 immortal=0 leaked=0"),
        "expected clean leak check on http-world-record, got stderr:\n{stderr}"
    );
}

// =========================================================================
// 2. Unified Single-Port Multi-Protocol Loopback Integration Test
//    (HTTP/1.1 pipelined + Alt-Svc + Date, WS 101 + masked frame,
//     Static 200/304/206 sendfile, HTTP/2 H2C + gRPC unary with trailers,
//     UDP QUIC + HTTP/3 + RFC 9297 H3 Datagram, Tier-2 Net.Http.Compat,
//     TLS ClientHello/ALPN detection, and Engine.Sim deterministic tick)
// =========================================================================

#[test]
fn net_http_unified_single_port_multi_protocol_loopback_and_compat() {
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
import engine/sim
import engine/sim/faults
import engine/types
import net/http/compat
import net/http/grpc
import net/http/hpack/codec
import net/http/router
import net/http/server
import net/http/static
import net/http/types
import net/http/v1/conn
import net/http/v1/parser
import net/http/v2/conn
import net/http/v2/frame
import net/http/v2/stream
import net/http/v3/conn
import net/http/v3/frame
import net/http/web-socket/frame
import net/quic/conn
import net/quic/types
import prim/atomic
import prim/sys/io/darwin
import text/http (HttpWireRequest, HttpWireResponse, http-response-text, req-path, resp-with-header)

foreign import ccall "mkdir" c-mkdir: I64 -> U16 -> [IO] I32
foreign import ccall "unlink" c-unlink: I64 -> [IO] I32
foreign import ccall "rmdir" c-rmdir: I64 -> [IO] I32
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

cstr-bytes: String -> Bytes
cstr-bytes s =
  let b = string-to-bytes s in
  let n = bytes-len b in
  let z = bytes-new (n + 1) in
  let _c = if n <= bytes-len z && n <= bytes-len b then bytes-copy-range z b 0 0 n else () in
  let _0 = if n < bytes-len z then bytes-set-u8 z n 0 else () in
  z

write-temp-file: String -> String -> [IO, MVar] Bool
write-temp-file path content = do
  let pb = string-to-bytes path
  open-res <- darwin-open-direct pb (wrapping-i64-to-i32 (bit-or-i64 (bit-or-i64 o-rdwr o-creat) o-trunc))
  case open-res of
    Err _ -> False
    Ok fd -> do
      let cb = string-to-bytes content
      let n = wrapping-i64-to-u32 (bytes-len-i64 cb)
      wr <- sys-held cb (darwin-pwrite-dma fd (bytes-data cb) n 0)
      _ <- darwin-close-fd fd
      eq-i32 wr (wrapping-u32-to-i32 n)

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

-- Find substring index in DMA or `4294967295`.
dma-find-loop: I64 -> U32 -> U32 -> Bytes -> Nat -> [MVar] U32
dma-find-loop hay pos limit needle n =
  if gt-u32 pos limit then 4294967295
  else if dma-contains-at hay pos needle 0 n then pos
  else dma-find-loop hay (wrapping-add-u32 pos 1) limit needle n

dma-find-str: I64 -> U32 -> String -> [MVar] U32
dma-find-str hay hlen s =
  let nb = string-to-bytes s in
  let n = bytes-len nb in
  let n32 = wrapping-i64-to-u32 (bytes-len-i64 nb) in
  if eq-u32 n32 0 || lt-u32 hlen n32 then 4294967295
  else dma-find-loop hay 0 (wrapping-sub-u32 hlen n32) nb n

find-cr-dma: I64 -> U32 -> U32 -> [MVar] U32
find-cr-dma base pos end =
  if ge-u32 pos end then end
  else if eq-u8 (raw-load-u8 (wrapping-add-i64 base (u32-to-i64 pos))) 13 then pos
  else find-cr-dma base (wrapping-add-u32 pos 1) end

dma-to-str: I64 -> U32 -> [MVar] String
dma-to-str addr len = do
  let n = u32-to-nat len
  let b = bytes-new n
  _ <- copy-dma-to-bytes-loop addr b 0 n
  case string-from-bytes b of
    Some s -> s
    None -> ""

copy-dma-to-bytes-loop: I64 -> Bytes -> Nat -> Nat -> [MVar] Unit
copy-dma-to-bytes-loop src dst i n =
  if i >= n then ()
  else if i < bytes-len dst then do
    v <- raw-load-u8 (wrapping-add-i64 src (nat-to-i64 i))
    let _ = bytes-set-u8 dst i v
    copy-dma-to-bytes-loop src dst (i + 1) n
  else ()

-- Ergonomic Tier-2 Text.Http handler mounted via Net.Http.Compat!
compat-legacy-handler: HttpWireRequest -> HttpWireResponse
compat-legacy-handler req =
  let body = string-concat "compat-ok:" (req-path req) in
  resp-with-header (http-response-text 200 body) "X-Tier" "2"

tcp-recv-until: HttpServer -> (HttpServer -> I64 -> I64 -> I64 -> U32 -> U32 -> U8 -> [MVar] U32)
  -> Fd -> I64 -> U32 -> U32 -> String -> U32 -> [IO, MVar] U32
tcp-recv-until srv compat-fn cfd dst cur cap needle tries = do
  found <- if gt-u32 cur 0 then dma-contains-str dst cur needle else False
  case found || eq-u32 tries 0 of
    True -> cur
    False -> do
      _ <- http-server-worker-tick-with-compat srv 0 0 compat-fn
      nr <- darwin-recv-dma cfd (wrapping-add-i64 dst (u32-to-i64 cur)) (saturating-sub-u32 cap cur)
      if gt-i32 nr 0 then
        tcp-recv-until srv compat-fn cfd dst (wrapping-add-u32 cur (wrapping-i32-to-u32 nr)) cap needle tries
        else if eq-i32 nr 0 then cur
        else do
          _ <- c-usleep 500
          tcp-recv-until srv compat-fn cfd dst cur cap needle (wrapping-sub-u32 tries 1)

tcp-send-all: HttpServer -> (HttpServer -> I64 -> I64 -> I64 -> U32 -> U32 -> U8 -> [MVar] U32)
  -> Fd -> I64 -> U32 -> U32 -> U32 -> [IO, MVar] Bool
tcp-send-all srv compat-fn cfd src off len tries =
  if ge-u32 off len then True
  else if eq-u32 tries 0 then False
  else do
    _ <- http-server-worker-tick-with-compat srv 0 0 compat-fn
    nw <- darwin-send-dma cfd (wrapping-add-i64 src (u32-to-i64 off)) (wrapping-sub-u32 len off)
    if gt-i32 nw 0 then
      tcp-send-all srv compat-fn cfd src (wrapping-add-u32 off (wrapping-i32-to-u32 nw)) len tries
      else do
        _ <- c-usleep 500
        tcp-send-all srv compat-fn cfd src off len (wrapping-sub-u32 tries 1)

-- Client-side H2 frame parser loop checking both stream 1 (/plaintext) and stream 3 (gRPC trailers=0).
scan-client-h2-loop: H2Conn -> I64 -> U32 -> U32 -> I64 -> U32 -> Bool -> Bool -> Bool -> [MVar] Bool
scan-client-h2-loop cli-h2 rx off len tx-tmp tx-pos got-h2-plain got-grpc-msg got-grpc-ok =
  if ge-u32 off len then got-h2-plain && got-grpc-msg && got-grpc-ok
  else do
    cf <- grpc-client-feed cli-h2 rx off len tx-tmp tx-pos 1024
    case eq-u32 cf.gcfr-kind grpc-cf-need-more || eq-u32 cf.gcfr-consumed 0 of
      True -> got-h2-plain && got-grpc-msg && got-grpc-ok
      False -> do
        let next-off = wrapping-add-u32 off cf.gcfr-consumed
        plain2 <- (
          if eq-u32 cf.gcfr-kind grpc-cf-data && eq-u32 cf.gcfr-stream-id 1 then
            dma-contains-str (wrapping-add-i64 rx (u32-to-i64 cf.gcfr-data-off)) cf.gcfr-data-len "Hello, World!"
          else got-h2-plain)
        gmsg2 <- (
          case eq-u32 cf.gcfr-kind grpc-cf-data && eq-u32 cf.gcfr-stream-id 3 of
            True -> do
              dec <- grpc-frame-decode-raw rx cf.gcfr-data-off (wrapping-add-u32 cf.gcfr-data-off cf.gcfr-data-len) grpc-default-max-message-size
              eq-u8 dec.gfd-state grpc-decode-ok && dma-contains-str dec.gfd-msg-addr dec.gfd-msg-len "grpc-echo-payload"
            False -> got-grpc-msg)
        gok2 <- (
          case eq-u32 cf.gcfr-kind grpc-cf-trailers && eq-u32 cf.gcfr-stream-id 3 of
            True -> do
              rm <- grpc-parse-response-headers (h2-conn-decoded-hdrs-addr cli-h2) (h2-conn-decoded-text-addr cli-h2) (u16-to-u32 cf.gcfr-hdr-count)
              ne-u8 rm.gres-has-grpc-status 0 && eq-u8 rm.gres-grpc-status grpc-code-ok
            False -> got-grpc-ok)
        scan-client-h2-loop cli-h2 rx next-off len tx-tmp cf.gcfr-tx-pos plain2 gmsg2 gok2

-- Encode a minimal H2 GET request on odd stream `sid` (`:method: GET`, `:scheme: http`, `:path`).
send-h2-get: H2Conn -> U32 -> String -> I64 -> U32 -> U32 -> [MVar] U32
send-h2-get cli-h2 sid path tx pos cap = do
  st <- h2-conn-streams cli-h2
  _ <- h2-stream-open st sid (u32-to-i64 h2-default-initial-window-size) (u32-to-i64 h2-default-initial-window-size)
  let hstart = wrapping-add-u32 pos h2-frame-header-len
  r1 <- hpack-encode-indexed tx hstart cap 2 -- `:method: GET`
  r2 <- hpack-encode-indexed tx r1.hw-next-pos cap 6 -- `:scheme: http`
  let pb = string-to-bytes path
  let plen = wrapping-i64-to-u32 (bytes-len-i64 pb)
  r3 <- hpack-encode-int-raw tx r2.hw-next-pos cap 4 0 4 -- literal without indexing, name idx 4 (`:path`)
  r4 <- hpack-encode-int-raw tx r3.hw-next-pos cap 7 0 (u32-to-u64 plen)
  _ <- copy-bytes-loop pb 0 (wrapping-add-i64 tx (u32-to-i64 r4.hw-next-pos)) (bytes-len pb)
  let hend = wrapping-add-u32 r4.hw-next-pos plen
  let hlen = wrapping-sub-u32 hend hstart
  _ <- h2-frame-write-headroom-raw (wrapping-add-i64 tx (u32-to-i64 hstart)) h2-frame-headers (bit-or-u8 h2-flag-end-headers h2-flag-end-stream) sid hlen
  hend

pump-h3-udp-loop: HttpServer -> Fd -> QuicConn -> H3Conn -> I64 -> I64 -> I64 -> U64 -> U32 -> [IO, MVar] U64
pump-h3-udp-loop srv cli-ufd cli-q cli-h3 pkt-buf srv-sa src-sa now-ns rounds =
  if eq-u32 rounds 0 then now-ns
  else do
    need1 <- quic-conn-needs-crypto-step cli-q
    _ <- (case need1 of
      True -> do
        _ <- quic-conn-step-crypto cli-q now-ns
        ()
      False -> ())
    est1 <- quic-conn-is-established cli-q
    _ <- (case est1 of
      True -> do
        _ <- h3-conn-init-quic-streams cli-h3 cli-q
        ()
      False -> ())
    tx <- quic-conn-poll-tx cli-q pkt-buf 2048 now-ns
    _ <- (case ne-u8 tx.tx-ok 0 of
      True -> do
        _ <- darwin-udp-sendto-dma cli-ufd pkt-buf tx.tx-len srv-sa
        ()
      False -> ())
    _ <- http-server-worker-tick srv 0 0
    nr <- darwin-udp-recvfrom-dma cli-ufd pkt-buf 2048 src-sa 0
    let t1 = wrapping-add-u64 now-ns 2000000
    _ <- (case gt-i32 nr 0 of
      True -> do
        _ <- quic-conn-on-datagram cli-q pkt-buf (wrapping-i32-to-u32 nr) 1 t1
        ()
      False -> ())
    need2 <- quic-conn-needs-crypto-step cli-q
    _ <- (case need2 of
      True -> do
        _ <- quic-conn-step-crypto cli-q t1
        ()
      False -> ())
    est2 <- quic-conn-is-established cli-q
    _ <- (case est2 of
      True -> do
        _ <- h3-conn-poll-quic cli-h3 cli-q
        ()
      False -> ())
    _ <- c-usleep 500
    pump-h3-udp-loop srv cli-ufd cli-q cli-h3 pkt-buf srv-sa src-sa (wrapping-add-u64 t1 1000000) (wrapping-sub-u32 rounds 1)

build-router: [IO, MVar] Result String RouterFrozen
build-router =
  let b0 = router-builder-new () in
  case router-add b0 route-method-get "/plaintext" 1 of
    Err e -> Err e
    Ok b1 -> case router-add b1 route-method-get "/json" 2 of
      Err e -> Err e
      Ok b2 -> case router-add b2 route-method-get "/users/:id" 3 of
        Err e -> Err e
        Ok b3 -> case router-add b3 route-method-get "/static/*path" 4 of
          Err e -> Err e
          Ok b4 -> case router-add b4 route-method-get "/ws" 5 of
            Err e -> Err e
            Ok b5 -> case router-add b5 route-method-post "/echo.EchoService/Unary" 6 of
              Err e -> Err e
              Ok b6 -> case router-add b6 route-method-get "/compat/hello" 7 of
                Err e -> Err e
                Ok b7 -> router-freeze b7

test-sim-determinism: forall r. RouterFrozen -> [IO, IO r, Mut r, MVar] Bool
test-sim-determinism router = do
  let cfg = http-server-config-with-port 8443 (http-server-config-default ())
  srv-res <- http-server-new-embedded cfg router
  case srv-res of
    Err _ -> False
    Ok sim-srv -> do
      _ <- http-server-bind-inline-route sim-srv 1 200 "text/plain" "Hello, World!"
      w <- sim-world-new 42 faults-clean
      (cli-fd, srv-fd) <- sim-tcp-pair w 1 2
      _ <- sim-tcp-send w cli-fd (string-to-bytes "GET /plaintext HTTP/1.1\r\nHost: sim\r\n\r\n")
      _ <- sim-world-run-until-idle w
      _ <- http-server-sim-tick w sim-srv srv-fd (fd-invalid ())
      _ <- sim-world-run-until-idle w
      recv-res <- sim-tcp-recv w cli-fd 4096
      ok <- (case recv-res of
        Err _ -> False
        Ok resp-b -> do
          let resp-s = (case string-from-bytes resp-b of Some s -> s; None -> "")
          let len-ok = bytes-len resp-b > 80
          st <- http-server-stats sim-srv
          len-ok && eq-u64 st.stats-h1-requests 1 && eq-u64 st.stats-ticks 1 && (resp-s /= ""))
      _ <- http-server-destroy sim-srv
      ok

main: forall r. [IO, IO r, Mut r, MVar] Int
main = do
  let static-dir = "/tmp/cinch-unified-test-static"
  let static-file = "/tmp/cinch-unified-test-static/hello.txt"
  let dir-c = cstr-bytes static-dir
  _ <- sys-held dir-c (c-mkdir (bytes-data dir-c) 493)
  _ <- write-temp-file static-file "0123456789ABCDEF-cinch-static!"
  rtr-res <- build-router ()
  case rtr-res of
    Err _ -> 10
    Ok router -> do
      let cfg = http-server-config-with-alt-svc 1 86400 (http-server-config-default ())
      srv-res <- http-server-new cfg router
      case srv-res of
        Err _ -> do
          _ <- router-destroy router
          11
        Ok srv -> do
          _ <- http-server-bind-inline-route srv 1 200 "text/plain" "Hello, World!"
          _ <- http-server-bind-inline-route srv 2 200 "application/json" "{\"message\":\"Hello, World!\"}"
          _ <- http-server-bind-param-route srv 3 200 "text/plain" "user:" ""
          _ <- http-server-bind-static-route srv 4
          _ <- http-server-bind-ws-route srv 5 0
          _ <- http-server-bind-grpc-route srv 6
          _ <- http-server-bind-compat-route srv 7
          let compat-fn = compat-adapt-handler compat-legacy-handler
          sc-opt <- static-cache-new (string-to-bytes static-dir) (string-to-bytes "index.html") 16 5000000000
          case sc-opt of
            None -> do
              _ <- http-server-destroy srv
              _ <- router-destroy router
              12
            Some scache -> do
              _ <- http-server-attach-static srv scache "/static"
              port <- http-server-port srv
              buf-u <- engine-dma-alloc 32768 4096
              let tx-buf = wrapping-u64-to-i64 buf-u
              let rx-buf = wrapping-add-i64 tx-buf 16384

              -- 0. Protocol auto-detection checks (TLS 0x16 0x03, ALPN h2/http1.1, H2C, H1)
              _ <- raw-store-u8 tx-buf 0x16
              _ <- raw-store-u8 (wrapping-add-i64 tx-buf 1) 0x03
              dtls <- http-server-detect-tcp-proto tx-buf 2
              let det-tls = eq-u8 dtls proto-detect-tls
              _ <- copy-str-dma "h2" tx-buf
              ah2 <- http-server-detect-alpn tx-buf 2
              let alpn-h2 = eq-u8 ah2 proto-mode-h2
              _ <- copy-str-dma "http/1.1" tx-buf
              ah1 <- http-server-detect-alpn tx-buf 8
              let alpn-h1 = eq-u8 ah1 proto-mode-h1
              let ok-detect = det-tls && alpn-h2 && alpn-h1

              -- 1. Live HTTP/1.1 pipelined keep-alive: /plaintext + /json + /users/42
              ok-h1 <- (do
                c1 <- darwin-tcp-connect-nonblock ipv4-loopback port
                case c1 of
                  Err _ -> False
                  Ok cfd -> do
                    let reqs = "GET /plaintext HTTP/1.1\r\nHost: localhost\r\n\r\nGET /json HTTP/1.1\r\nHost: localhost\r\n\r\nGET /users/42 HTTP/1.1\r\nHost: localhost\r\n\r\n"
                    nreq <- copy-str-dma reqs tx-buf
                    _ <- tcp-send-all srv compat-fn cfd tx-buf 0 nreq 40
                    got <- tcp-recv-until srv compat-fn cfd rx-buf 0 16384 "user:42" 80
                    _ <- darwin-close-fd cfd
                    dma-contains-str rx-buf got "Hello, World!"
                      && dma-contains-str rx-buf got "{\"message\":\"Hello, World!\"}"
                      && dma-contains-str rx-buf got "user:42"
                      && dma-contains-str rx-buf got "Alt-Svc: h3="
                      && dma-contains-str rx-buf got "Date: ")

              -- 2. Live HTTP/1.1 -> WebSocket 101 Switching Protocols + masked frame round-trip
              ok-ws <- (do
                c2 <- darwin-tcp-connect-nonblock ipv4-loopback port
                case c2 of
                  Err _ -> False
                  Ok cfd -> do
                    let upg = "GET /ws HTTP/1.1\r\nHost: localhost\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
                    nupg <- copy-str-dma upg tx-buf
                    _ <- tcp-send-all srv compat-fn cfd tx-buf 0 nupg 40
                    got1 <- tcp-recv-until srv compat-fn cfd rx-buf 0 16384 "\r\n\r\n" 80
                    upg-ok <- (dma-contains-str rx-buf got1 "HTTP/1.1 101 Switching Protocols"
                      && dma-contains-str rx-buf got1 "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=")
                    let msg-buf = wrapping-add-i64 tx-buf 4096
                    mlen <- copy-str-dma "hello-ws-masked" msg-buf
                    flen <- ws-frame-encode-masked-raw tx-buf 256 True ws-op-text 0xDEADBEEF msg-buf mlen
                    _ <- tcp-send-all srv compat-fn cfd tx-buf 0 flen 40
                    got2 <- tcp-recv-until srv compat-fn cfd rx-buf 0 16384 "hello-ws-masked" 80
                    _ <- darwin-close-fd cfd
                    upg-ok && dma-contains-str rx-buf got2 "hello-ws-masked")

              -- 3. Live Static File GET /static/hello.txt (200 sendfile, 304 If-None-Match, 206 Range)
              ok-static <- (do
                c3 <- darwin-tcp-connect-nonblock ipv4-loopback port
                case c3 of
                  Err _ -> False
                  Ok cfd -> do
                    let req200 = "GET /static/hello.txt HTTP/1.1\r\nHost: localhost\r\n\r\n"
                    n200 <- copy-str-dma req200 tx-buf
                    _ <- tcp-send-all srv compat-fn cfd tx-buf 0 n200 40
                    got200 <- tcp-recv-until srv compat-fn cfd rx-buf 0 16384 "0123456789ABCDEF-cinch-static!" 80
                    ok-s200 <- (dma-contains-str rx-buf got200 "HTTP/1.1 200 OK"
                      && dma-contains-str rx-buf got200 "0123456789ABCDEF-cinch-static!")
                    -- Extract ETag value for 304 If-None-Match
                    et-pos <- dma-find-str rx-buf got200 "ETag: "
                    etag-str <- (
                      case ne-u32 et-pos 4294967295 of
                        True -> do
                          let vstart = wrapping-add-u32 et-pos 6
                          vend <- find-cr-dma rx-buf vstart got200
                          dma-to-str (wrapping-add-i64 rx-buf (u32-to-i64 vstart)) (saturating-sub-u32 vend vstart)
                        False -> "\"missing\"")
                    let req304 = string-concat-all ["GET /static/hello.txt HTTP/1.1\r\nHost: localhost\r\nIf-None-Match: ", etag-str, "\r\n\r\n"]
                    n304 <- copy-str-dma req304 tx-buf
                    _ <- tcp-send-all srv compat-fn cfd tx-buf 0 n304 40
                    got304 <- tcp-recv-until srv compat-fn cfd rx-buf 0 16384 "\r\n\r\n" 80
                    ok-s304 <- dma-contains-str rx-buf got304 "HTTP/1.1 304 Not Modified"
                    let req206 = "GET /static/hello.txt HTTP/1.1\r\nHost: localhost\r\nRange: bytes=10-15\r\nConnection: close\r\n\r\n"
                    n206 <- copy-str-dma req206 tx-buf
                    _ <- tcp-send-all srv compat-fn cfd tx-buf 0 n206 40
                    got206 <- tcp-recv-until srv compat-fn cfd rx-buf 0 16384 "ABCDEF" 80
                    _ <- darwin-close-fd cfd
                    ok-s206 <- (dma-contains-str rx-buf got206 "HTTP/1.1 206 Partial Content"
                      && dma-contains-str rx-buf got206 "Content-Range: bytes 10-15/30"
                      && dma-contains-str rx-buf got206 "ABCDEF")
                    ok-s200 && ok-s304 && ok-s206)

              -- 4. Live HTTP/2 (PRI * HTTP/2.0) multiplexed GET /plaintext (stream 1) + gRPC /echo.EchoService/Unary (stream 3, grpc-status: 0)
              ok-h2-grpc <- (do
                c4 <- darwin-tcp-connect-nonblock ipv4-loopback port
                case c4 of
                  Err _ -> False
                  Ok cfd -> do
                    cli-h2 <- h2-conn-new h2-role-client 16
                    p0 <- h2-preface-write-dma tx-buf 0 4096
                    p1 <- h2-conn-write-initial-settings cli-h2 tx-buf p0 4096
                    p2 <- send-h2-get cli-h2 1 "/plaintext" tx-buf p1 4096
                    let gpath = wrapping-add-i64 tx-buf 8192
                    gplen <- copy-str-dma "/echo.EchoService/Unary" gpath
                    let gauth = wrapping-add-i64 tx-buf 8320
                    galen <- copy-str-dma "localhost" gauth
                    let gpay = wrapping-add-i64 tx-buf 8448
                    gpaylen <- copy-str-dma "grpc-echo-payload" gpay
                    w1 <- grpc-send-request-headers cli-h2 3 gpath gplen gauth galen 0 tx-buf p2 4096
                    w2 <- grpc-send-message cli-h2 3 0 gpay gpaylen 1 tx-buf w1.wr-tx-pos 4096
                    _ <- tcp-send-all srv compat-fn cfd tx-buf 0 w2.wr-tx-pos 40
                    got <- tcp-recv-until srv compat-fn cfd rx-buf 0 16384 "grpc-status" 100
                    _ <- darwin-close-fd cfd
                    let tx-tmp = wrapping-add-i64 tx-buf 10240
                    parsed-ok <- scan-client-h2-loop cli-h2 rx-buf 0 got tx-tmp 0 False False False
                    _ <- h2-conn-destroy cli-h2
                    parsed-ok)

              -- 5. Live UDP QUIC + HTTP/3 on the exact same port: GET /plaintext + RFC 9297 H3 Datagram
              ok-h3 <- (do
                u5 <- darwin-udp-bind-reuseport 0
                case u5 of
                  Err _ -> False
                  Ok (cli-ufd, _) -> do
                    let scid = quic-cid-encode-core (core-id 0) 101 0 8
                    let dcid = quic-cid-encode-core (core-id 0) 202 0 8
                    t0 <- darwin-clock-monotonic-ns ()
                    cli-q <- quic-conn-new-client scid dcid 1 1280 t0 54321
                    h3-opt <- h3-conn-new h3-role-client
                    case h3-opt of
                      None -> do
                        _ <- quic-conn-destroy cli-q
                        _ <- darwin-close-fd cli-ufd
                        False
                      Some cli-h3 -> do
                        let srv-sa = wrapping-add-i64 tx-buf 12288
                        let src-sa = wrapping-add-i64 tx-buf 12320
                        _ <- darwin-sockaddr-write-dma srv-sa ipv4-loopback port
                        t1 <- pump-h3-udp-loop srv cli-ufd cli-q cli-h3 tx-buf srv-sa src-sa t0 30
                        let h3-path = wrapping-add-i64 rx-buf 8192
                        h3-plen <- copy-str-dma "/plaintext" h3-path
                        let h3-auth = wrapping-add-i64 rx-buf 8320
                        h3-alen <- copy-str-dma "localhost" h3-auth
                        sid <- h3-conn-send-request-quic cli-h3 cli-q method-code-get h3-path h3-plen h3-auth h3-alen 0 0
                        let dg-pay = wrapping-add-i64 rx-buf 8448
                        dg-len <- copy-str-dma "rfc9297-dgram" dg-pay
                        _ <- h3-conn-send-datagram cli-h3 cli-q sid dg-pay dg-len
                        _ <- pump-h3-udp-loop srv cli-ufd cli-q cli-h3 tx-buf srv-sa src-sa t1 25
                        let dg-out = wrapping-add-i64 rx-buf 8704
                        dg-rx <- h3-conn-recv-datagram cli-h3 cli-q dg-out 64
                        h3-st <- h3-conn-req-status cli-h3 sid
                        last-len <- h3-conn-last-data-len cli-h3
                        h3-body-ok <- dma-contains-str (h3-conn-last-data-addr cli-h3) last-len "Hello, World!"
                        dg-ok <- (ne-u8 dg-rx.h3dg-ok 0 && dma-contains-str dg-out dg-rx.h3dg-payload-len "rfc9297-dgram")
                        _ <- h3-conn-destroy cli-h3
                        _ <- quic-conn-destroy cli-q
                        _ <- darwin-close-fd cli-ufd
                        eq-u16 h3-st 200 && h3-body-ok && dg-ok)

              -- 6. Tier-2 Net.Http.Compat route round-trip over live loopback + direct compat-serve-h1-dma
              ok-compat <- (do
                c6 <- darwin-tcp-connect-nonblock ipv4-loopback port
                case c6 of
                  Err _ -> False
                  Ok cfd -> do
                    let req = "GET /compat/hello HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
                    nreq <- copy-str-dma req tx-buf
                    _ <- tcp-send-all srv compat-fn cfd tx-buf 0 nreq 40
                    got <- tcp-recv-until srv compat-fn cfd rx-buf 0 16384 "compat-ok:/compat/hello" 80
                    _ <- darwin-close-fd cfd
                    live-ok <- (dma-contains-str rx-buf got "HTTP/1.1 200 OK"
                      && dma-contains-str rx-buf got "X-Tier: 2"
                      && dma-contains-str rx-buf got "compat-ok:/compat/hello")
                    -- Also verify direct compat-request-from-dma + compat-write-response-dma with custom header
                    let hdrs-tmp = wrapping-add-i64 tx-buf 8192
                    rv <- h1-parse-request-dma tx-buf 0 nreq 0 hdrs-tmp
                    w2 <- compat-serve-h1-dma compat-legacy-handler rv tx-buf 0 0 (http-server-clock srv) True port 86400 rx-buf 0 4096
                    direct-ok <- (gt-u32 w2 0
                      && dma-contains-str rx-buf w2 "X-Tier: 2"
                      && dma-contains-str rx-buf w2 "compat-ok:/compat/hello")
                    live-ok && direct-ok)

              -- 7. Deterministic Engine.Sim tick check
              ok-sim <- test-sim-determinism router

              st <- http-server-stats srv
              _ <- engine-dma-free buf-u 32768
              _ <- static-cache-destroy scache
              _ <- http-server-destroy srv
              _ <- router-destroy router
              let fc = cstr-bytes static-file
              _ <- sys-held fc (c-unlink (bytes-data fc))
              _ <- sys-held dir-c (c-rmdir (bytes-data dir-c))
              if not ok-detect then 20
                else if not ok-h1 then 21
                else if not ok-ws then 22
                else if not ok-static then 23
                else if not ok-h2-grpc then 24
                else if not ok-h3 then 25
                else if not ok-compat then 26
                else if not ok-sim then 27
                else if eq-u64 st.stats-h1-requests 0 then 28
                else if eq-u64 st.stats-h2-requests 0 then 29
                else if eq-u64 st.stats-h3-requests 0 then 30
                else if eq-u64 st.stats-h3-datagrams 0 then 31
                else if eq-u64 st.stats-ws-upgrades 0 then 32
                else if eq-u64 st.stats-grpc-calls 0 then 33
                else if eq-u64 st.stats-static-hits 0 then 34
                else 0
"#;
    build_and_run_leak_checked("single-port-loopback", src, 0);
}

// =========================================================================
// 3. Steady-State 25,000 Unified Tier-1 Dispatch Cycles (H1 + H2 + H3)
//    Asserting allocs == 0, atomic_rc == 0, and CINCH_LEAK_CHECK=1 (leaked=0)
// =========================================================================

#[test]
fn net_http_unified_25000_tier1_dispatch_cycles_zero_alloc_zero_atomic_rc() {
    let src = r#"
import data/bool
import data/bytes
import data/core
import data/machine
import data/nat
import data/option
import data/result
import data/string
import engine/types
import net/http/hpack/codec
import net/http/router
import net/http/server
import net/http/types
import net/http/v1/conn
import net/http/v2/conn
import net/http/v2/frame
import net/http/v2/stream
import net/http/v3/conn
import prim/atomic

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

-- Build a single H2 GET /plaintext HEADERS frame with stream-id `sid` directly in DMA (`#[no-alloc]`).
#[no-alloc]
write-h2-get-frame: I64 -> U32 -> I64 -> U32 -> [MVar] U32
write-h2-get-frame dst sid path-addr path-len = do
  let hstart = h2-frame-header-len
  r1 <- hpack-encode-indexed dst hstart 256 2 -- :method GET
  r2 <- hpack-encode-indexed dst r1.hw-next-pos 256 6 -- :scheme http
  r3 <- hpack-encode-int-raw dst r2.hw-next-pos 256 4 0 4 -- :path literal
  r4 <- hpack-encode-int-raw dst r3.hw-next-pos 256 7 0 (u32-to-u64 path-len)
  _ <- copy-dma-raw (wrapping-add-i64 dst (u32-to-i64 r4.hw-next-pos)) path-addr path-len
  let hend = wrapping-add-u32 r4.hw-next-pos path-len
  let hlen = wrapping-sub-u32 hend hstart
  _ <- h2-frame-write-headroom-raw (wrapping-add-i64 dst (u32-to-i64 hstart)) h2-frame-headers (bit-or-u8 h2-flag-end-headers h2-flag-end-stream) sid hlen
  hend

#[no-alloc]
copy-dma-raw: I64 -> I64 -> U32 -> [MVar] Unit
copy-dma-raw dst src rem =
  if eq-u32 rem 0 then ()
  else do
    v <- raw-load-u8 src
    _ <- raw-store-u8 dst v
    copy-dma-raw (wrapping-add-i64 dst 1) (wrapping-add-i64 src 1) (wrapping-sub-u32 rem 1)

-- Steady-state #[no-alloc] loop executing 25,000 unified Tier-1 dispatch cycles
-- covering HTTP/1.1 + HTTP/2 + HTTP/3 routing and response serialization!
#[no-alloc]
tier1-bench-loop: HttpServer -> H2Conn -> H3Conn
  -> I64 -> I64 -> U32 -> I64 -> I64
  -> I64 -> I64 -> U32
  -> I64 -> U32
  -> I64
  -> U32 -> U32 -> U64 -> [MVar] U64
tier1-bench-loop srv h2 h3 h1-slot h1-rx h1-rx-len hdrs rv h2-rx path-addr path-len h3-rx h3-rx-len tx i n acc =
  if ge-u32 i n then acc
  else do
    -- 1. HTTP/1.1 Tier-1 parse + route + Date + Alt-Svc + serialize
    _ <- h1-conn-slot-init h1-slot 16
    w1 <- http-server-dispatch-h1-dma srv h1-slot h1-rx 0 h1-rx-len hdrs rv tx 0 2048
    -- 2. HTTP/2 Tier-1 frame feed + HPACK decode + route + HEADERS+DATA encode
    let sid2 = wrapping-add-u32 (wrapping-shl-u32 i 1) 1
    f2-len <- write-h2-get-frame h2-rx sid2 path-addr path-len
    fr2 <- http-server-dispatch-h2-dma srv h2 h2-rx 0 f2-len tx 0 2048
    -- 3. HTTP/3 Tier-1 frame feed + QPACK decode + route + zero-HOL HEADERS+DATA encode
    let sid3 = wrapping-shl-u64 (u32-to-u64 i) 2
    w3 <- http-server-dispatch-h3-dma srv h3 sid3 h3-rx h3-rx-len 1 tx 0 2048
    let step-sum = wrapping-add-u64 (u32-to-u64 w1) (wrapping-add-u64 (u32-to-u64 fr2.fr-tx-pos) (u32-to-u64 w3))
    tier1-bench-loop srv h2 h3 h1-slot h1-rx h1-rx-len hdrs rv h2-rx path-addr path-len h3-rx h3-rx-len tx (wrapping-add-u32 i 1) n (wrapping-add-u64 acc step-sum)

main: [IO, MVar] Int
main = do
  let b0 = router-builder-new ()
  case router-add b0 route-method-get "/plaintext" 1 of
    Err _ -> 10
    Ok b1 -> case router-add b1 route-method-get "/users/:id" 2 of
      Err _ -> 11
      Ok b2 -> do
        rf-res <- router-freeze b2
        case rf-res of
          Err _ -> 12
          Ok router -> do
            let cfg = http-server-config-with-port 8443 (http-server-config-default ())
            srv-res <- http-server-new-embedded cfg router
            case srv-res of
              Err _ -> do
                _ <- router-destroy router
                13
              Ok srv -> do
                _ <- http-server-bind-inline-route srv 1 200 "text/plain" "Hello, World!"
                _ <- http-server-bind-param-route srv 2 200 "text/plain" "user:" ""
                _ <- http-server-refresh-clock srv 1795800000
                h2 <- h2-conn-new h2-role-server 16
                h3-opt <- h3-conn-new h3-role-server
                case h3-opt of
                  None -> do
                    _ <- h2-conn-destroy h2
                    _ <- http-server-destroy srv
                    _ <- router-destroy router
                    14
                  Some h3 -> do
                    slab <- engine-dma-alloc 32768 4096
                    let base = wrapping-u64-to-i64 slab
                    let h1-slot = base
                    let hdrs = wrapping-add-i64 base 256
                    let rv = wrapping-add-i64 base 2048
                    let h1-rx = wrapping-add-i64 base 4096
                    let h2-rx = wrapping-add-i64 base 8192
                    let h3-rx = wrapping-add-i64 base 12288
                    let path-buf = wrapping-add-i64 base 16384
                    let auth-buf = wrapping-add-i64 base 16640
                    let qtmp = wrapping-add-i64 base 17408
                    let tx = wrapping-add-i64 base 20480
                    -- Pre-populate H1 request, H2 preface + open state, and H3 request frame
                    h1-len <- copy-str-dma "GET /users/42 HTTP/1.1\r\nHost: bench\r\n\r\n" h1-rx
                    plen <- copy-str-dma "/plaintext" path-buf
                    alen <- copy-str-dma "bench" auth-buf
                    -- Advance server H2Conn past 24-byte preface into Open state
                    pref-len <- h2-preface-write-dma h2-rx 0 256
                    _ <- h2-conn-feed h2 h2-rx 0 pref-len tx 0 2048
                    -- Raise H2 connection send window to sustain 25,000 responses without stalling
                    wu-len <- h2-write-window-update-dma h2-rx 0 256 0 1000000000
                    _ <- h2-conn-feed h2 h2-rx 0 wu-len tx 0 2048
                    -- Pre-encode zero-HOL H3 request frame
                    h3-len <- h3-encode-request-raw h3-rx 0 2048 method-code-get path-buf plen auth-buf alen 0 0 qtmp 1024
                    -- Reset thread allocation & atomic RC counters immediately before the 25,000-cycle hot loop
                    _ <- engine-thread-counters-reset ()
                    total-bytes <- tier1-bench-loop srv h2 h3 h1-slot h1-rx h1-len hdrs rv h2-rx path-buf plen h3-rx h3-len tx 0 25000 0
                    allocs <- engine-thread-alloc-count ()
                    atomic-rcs <- engine-thread-atomic-rc-count ()
                    st <- http-server-stats srv
                    _ <- engine-dma-free slab 32768
                    _ <- h3-conn-destroy h3
                    _ <- h2-conn-destroy h2
                    _ <- http-server-destroy srv
                    _ <- router-destroy router
                    if ne-u64 allocs 0 then 41
                      else if ne-u64 atomic-rcs 0 then 42
                      else if ne-u64 st.stats-h1-requests 25000 then 43
                      else if ne-u64 st.stats-h2-requests 25000 then 44
                      else if ne-u64 st.stats-h3-requests 25000 then 45
                      else if eq-u64 total-bytes 0 then 46
                      else 0
"#;
    build_and_run_leak_checked("25000-cycles-zero-alloc", src, 0);
}
