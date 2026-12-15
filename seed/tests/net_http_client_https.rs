//! End-to-end live loopback HTTPS (TLS 1.3 / safe TLS 1.2 + ALPN `h2` / `http/1.1` -> pooled
//! `Net.Tls.Fast` hardware AES-GCM / ChaCha20-Poly1305 record offload), dual-stack
//! IPv4 + IPv6 (`[::1]`) DNS/SSRF validation, redirect downgrade / credential
//! stripping, and SNI origin pool isolation tests for `Net.Http.Client`.
//!
//! Routed through `common::drive_with_profile_opts` with `CINCH_RC_DEBUG=1`
//! and `CINCH_LEAK_CHECK=1` (`leaked=0`) so the exact same suite runs against
//! both the Rust seed and Stage 3.

mod common;

use cinch::check::StageMode;
use cinch::core::TargetProfile;
use cinch::driver::{DriverOptions, Mode};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn fresh_dir(tag: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "cinch-net-http-client-https-{tag}-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn cinch_str_lit(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\r' => out.push_str("\\r"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn ed25519_fixture() -> (String, String, String, i64) {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/tls-vectors.json"))
            .expect("parse tls-vectors.json");
    let ed = &fixture["certs"].as_array().unwrap()[0];
    (
        cinch_str_lit(ed["root_pem"].as_str().unwrap()),
        cinch_str_lit(ed["chain_pem"].as_str().unwrap()),
        cinch_str_lit(ed["key_pem"].as_str().unwrap()),
        ed["now_unix"].as_i64().unwrap(),
    )
}

fn inject_ed25519(template: &str) -> String {
    let (root, chain, key, now) = ed25519_fixture();
    template
        .replace("__ED_ROOT__", &root)
        .replace("__ED_CHAIN__", &chain)
        .replace("__ED_KEY__", &key)
        .replace("__VALID_NOW__", &now.to_string())
}

fn ecdsa_fixture() -> (String, String, String, i64) {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/tls-vectors.json"))
            .expect("parse tls-vectors.json");
    let ec = &fixture["certs"].as_array().unwrap()[1];
    (
        cinch_str_lit(ec["root_pem"].as_str().unwrap()),
        cinch_str_lit(ec["chain_pem"].as_str().unwrap()),
        cinch_str_lit(ec["key_pem"].as_str().unwrap()),
        ec["now_unix"].as_i64().unwrap(),
    )
}

fn inject_ecdsa(template: &str) -> String {
    let (root, chain, key, now) = ecdsa_fixture();
    template
        .replace("__EC_ROOT__", &root)
        .replace("__EC_CHAIN__", &chain)
        .replace("__EC_KEY__", &key)
        .replace("__VALID_NOW__", &now.to_string())
}

fn build_and_run_leak_checked(tag: &str, src: &str, expected_code: i32) -> (String, String) {
    let dir = fresh_dir(tag);
    std::fs::write(dir.join("Main.cinch"), src).expect("write Main.cinch");
    let exe = dir.join(format!("hc-https-{tag}"));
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
// Test 1: Live Loopback HTTPS + HTTP/1.1 Keep-Alive (IPv4 + IPv6 `[::1]`)
//   - DNS resolution (`localhost`) + SSRF check -> TLS 1.3 handshake ->
//     `Net.Tls.Fast` hardware AEAD offload -> 20 keep-alive HTTPS requests
//     verifying 19 TLS pool hits / 1 handshake!
//   - Live IPv6 (`https://[::1]:port/`) keep-alive + pool isolation from IPv4!
// =========================================================================

#[test]
fn https_h1_keepalive_20_requests_ipv4_and_ipv6_loopback() {
    let src = inject_ed25519(
        r#"
import crypto/tls
import crypto/x509
import data/bool
import data/bytes
import data/list
import data/machine
import data/mutable/var
import data/nat
import data/option
import data/result
import data/string
import engine/reactor/darwin
import engine/types
import net/http/client
import net/http/client/policy
import net/tls/fast
import prim/atomic

-- Minimal in-process TLS 1.3 + HTTP/1.1 keep-alive server using Net.Tls.Fast!
-- State: phase (0=idle, 1=handshaking, 2=established), fd, hs, fast, rx-wire-len, rx-plain-len
data TlsH1SrvConn
  | SrvIdle: TlsH1SrvConn
  | SrvHs: Fd -> TlsFastHandshake -> TlsH1SrvConn
  | SrvEst: Fd -> TlsFastConn -> U32 -> U32 -> TlsH1SrvConn

make-entropy: U8 -> Bytes
make-entropy seed =
  let b = bytes-new 64 in
  let _ = fill-ent b 0 64 seed in
  b

fill-ent: Bytes -> Nat -> Nat -> U8 -> Unit
fill-ent b i n seed =
  if i >= n then ()
  else if i < bytes-len b then
    let _ = bytes-set-u8 b i (wrapping-add-u8 (wrapping-i64-to-u8 (nat-to-i64 i)) seed) in
    fill-ent b (i + 1) n seed
  else ()

copy-bytes-to-dma: Bytes -> Nat -> I64 -> Nat -> [MVar] Unit
copy-bytes-to-dma src i dst n =
  if i >= n then ()
  else if i < bytes-len src then do
    _ <- raw-store-u8 (wrapping-add-i64 dst (nat-to-i64 i)) (bytes-get-u8 src i)
    copy-bytes-to-dma src (i + 1) dst n
  else ()

copy-str-to-dma: String -> I64 -> [MVar] U32
copy-str-to-dma s dst = do
  let b = string-to-bytes s
  let n = bytes-len b
  _ <- copy-bytes-to-dma b 0 dst n
  wrapping-i64-to-u32 (bytes-len-i64 b)

dma-to-bytes: I64 -> U32 -> [MVar] Bytes
dma-to-bytes src len = do
  let n = u32-to-nat len
  let b = bytes-new n
  _ <- copy-dma-loop src b 0 n
  b

copy-dma-loop: I64 -> Bytes -> Nat -> Nat -> [MVar] Unit
copy-dma-loop src dst i n =
  if i >= n then ()
  else if i < bytes-len dst then do
    v <- raw-load-u8 (wrapping-add-i64 src (nat-to-i64 i))
    let _ = bytes-set-u8 dst i v
    copy-dma-loop src dst (i + 1) n
  else ()

shift-left: I64 -> U32 -> U32 -> U32 -> [MVar] Unit
shift-left buf i skip rem =
  if ge-u32 i rem then ()
  else do
    v <- raw-load-u8 (wrapping-add-i64 buf (u32-to-i64 (wrapping-add-u32 skip i)))
    _ <- raw-store-u8 (wrapping-add-i64 buf (u32-to-i64 i)) v
    shift-left buf (wrapping-add-u32 i 1) skip rem

-- Find "\r\n\r\n" end offset (returns end offset > 0, or 0 if not found).
find-hdr-end: I64 -> U32 -> U32 -> [MVar] U32
find-hdr-end buf i len =
  if ge-u32 (wrapping-add-u32 i 3) len then 0
  else do
    b0 <- raw-load-u8 (wrapping-add-i64 buf (u32-to-i64 i))
    b1 <- raw-load-u8 (wrapping-add-i64 buf (u32-to-i64 (wrapping-add-u32 i 1)))
    b2 <- raw-load-u8 (wrapping-add-i64 buf (u32-to-i64 (wrapping-add-u32 i 2)))
    b3 <- raw-load-u8 (wrapping-add-i64 buf (u32-to-i64 (wrapping-add-u32 i 3)))
    if eq-u8 b0 13 && eq-u8 b1 10 && eq-u8 b2 13 && eq-u8 b3 10 then
        wrapping-add-u32 i 4
      else find-hdr-end buf (wrapping-add-u32 i 1) len

send-all-nb: Fd -> I64 -> U32 -> U32 -> [IO, MVar] Unit
send-all-nb fd addr off len =
  if ge-u32 off len then ()
  else do
    nw <- darwin-send-dma fd (wrapping-add-i64 addr (u32-to-i64 off)) (wrapping-sub-u32 len off)
    if gt-i32 nw 0 then send-all-nb fd addr (wrapping-add-u32 off (wrapping-i32-to-u32 nw)) len
      else ()

-- Tick one loopback TLS 1.3 + H1 keep-alive server.
-- `buf` layout (65536B):
--   +0..+20479     : rx-wire (20480B)
--   +20480..+40959 : rx-plain (20480B)
--   +40960..+61439 : tx-wire (20480B)
srv-tick: forall r.
     Fd -> TlsConfig -> I64 -> String
  -> Var r TlsH1SrvConn -> Var r U32 -> Var r U32
  -> [IO, Mut r, MVar] Unit
srv-tick lfd srv-cfg buf resp-str v-conn v-acc v-reqs =
  let rx-wire = buf in
  let rx-plain = wrapping-add-i64 buf 20480 in
  let tx-wire = wrapping-add-i64 buf 40960 in
  case var-read v-conn of
    SrvIdle ->
      case darwin-tcp-accept-nonblock lfd of
        Err _ -> ()
        Ok cfd -> do
          cur-acc <- var-read v-acc
          let nacc = wrapping-add-u32 cur-acc 1
          _ <- var-write v-acc nacc
          case tls-fast-server-new srv-cfg (make-entropy (wrapping-add-u8 55 (wrapping-u32-to-u8 nacc))) of
            Err _ -> do
              _ <- darwin-close-fd cfd
              ()
            Ok hs ->
              var-write v-conn (SrvHs cfd hs)
    SrvHs cfd hs -> do
      nr <- darwin-recv-dma cfd rx-wire 16384
      case gt-i32 nr 0 of
        True -> do
          chunk <- dma-to-bytes rx-wire (wrapping-i32-to-u32 nr)
          case tls-fast-server-feed hs chunk of
            Err _ -> do
              _ <- darwin-close-fd cfd
              var-write v-conn SrvIdle
            Ok (hs2, wire-out, app-out, _) -> do
              let wlen = wrapping-i64-to-u32 (bytes-len-i64 wire-out)
              _ <- if gt-u32 wlen 0 then send-all-nb cfd (bytes-data wire-out) 0 wlen else ()
              let _kw = bytes-len wire-out
              case tls-fast-server-handshake-complete hs2 of
                True -> do
                  fast <- tls-fast-server-handoff hs2
                  case tls-fast-conn-is-valid fast of
                    True -> do
                      let alen = wrapping-i64-to-u32 (bytes-len-i64 app-out)
                      _ <- if gt-u32 alen 0 then copy-bytes-to-dma app-out 0 rx-plain (u32-to-nat alen) else ()
                      var-write v-conn (SrvEst cfd fast 0 alen)
                    False -> do
                      _ <- darwin-close-fd cfd
                      var-write v-conn SrvIdle
                False ->
                  var-write v-conn (SrvHs cfd hs2)
        False ->
          case eq-i32 nr 0 of
            True -> do
              _ <- darwin-close-fd cfd
              var-write v-conn SrvIdle
            False -> ()
    SrvEst cfd fast wlen0 plen0 -> do
      nr <- darwin-recv-dma cfd (wrapping-add-i64 rx-wire (u32-to-i64 wlen0)) (saturating-sub-u32 20480 wlen0)
      case eq-i32 nr 0 of
        True -> do
          _ <- tls-fast-conn-destroy fast
          _ <- darwin-close-fd cfd
          var-write v-conn SrvIdle
        False -> do
          let wlen1 = if gt-i32 nr 0 then wrapping-add-u32 wlen0 (wrapping-i32-to-u32 nr) else wlen0
          -- Decrypt complete TLS 1.3 records in place
          dres <- srv-decrypt-loop fast rx-wire rx-plain wlen1 plen0
          let wlen2 = dres.sdr-wlen
          let plen2 = dres.sdr-plen
          case dres.sdr-closed of
            True -> do
              _ <- tls-fast-conn-destroy fast
              _ <- darwin-close-fd cfd
              var-write v-conn SrvIdle
            False -> do
              hend <- find-hdr-end rx-plain 0 plen2
              case gt-u32 hend 0 of
                True -> do
                  cur-reqs <- var-read v-reqs
                  _ <- var-write v-reqs (wrapping-add-u32 cur-reqs 1)
                  rlen <- copy-str-to-dma resp-str (wrapping-add-i64 tx-wire 5)
                  tw <- tls-fast-conn-seal-in-place fast tx-wire rlen 23
                  _ <- if gt-u32 tw 0 then send-all-nb cfd tx-wire 0 tw else ()
                  let rem = saturating-sub-u32 plen2 hend
                  _ <- if gt-u32 rem 0 then shift-left rx-plain 0 hend rem else ()
                  var-write v-conn (SrvEst cfd fast wlen2 rem)
                False ->
                  var-write v-conn (SrvEst cfd fast wlen2 plen2)

data SrvDecRes = {
  sdr-wlen: U32,
  sdr-plen: U32,
  sdr-closed: Bool,
  sdr-pad: U32,

}
srv-decrypt-loop: TlsFastConn -> I64 -> I64 -> U32 -> U32 -> [MVar] SrvDecRes
srv-decrypt-loop fast rx-wire rx-plain wlen plen =
  if lt-u32 wlen 5 then SrvDecRes wlen plen False 0
  else do
    b3 <- raw-load-u8 (wrapping-add-i64 rx-wire 3)
    b4 <- raw-load-u8 (wrapping-add-i64 rx-wire 4)
    let rlen = bit-or-u32 (wrapping-shl-u32 (u8-to-u32 b3) 8) (u8-to-u32 b4)
    let tot = wrapping-add-u32 rlen 5
    case lt-u32 wlen tot of
      True -> SrvDecRes wlen plen False 0
      False -> do
        rec <- tls-fast-conn-open-in-place fast rx-wire tot
        let rem = wrapping-sub-u32 wlen tot
        if not (tls-fast-record-ok rec) then SrvDecRes 0 plen True 0
          else if eq-u8 rec.rec-inner-type 21 then SrvDecRes 0 plen True 0
          else do
            let pay-len = if eq-u8 rec.rec-inner-type 23 then rec.rec-payload-len else 0
            _ <- copy-dma-raw (wrapping-add-i64 rx-plain (u32-to-i64 plen)) rec.rec-addr pay-len
            _ <- if gt-u32 rem 0 then shift-left rx-wire 0 tot rem else ()
            srv-decrypt-loop fast rx-wire rx-plain rem (wrapping-add-u32 plen pay-len)

copy-dma-raw: I64 -> I64 -> U32 -> [MVar] Unit
copy-dma-raw dst src n =
  if eq-u32 n 0 then ()
  else do
    b <- raw-load-u8 src
    _ <- raw-store-u8 dst b
    copy-dma-raw (wrapping-add-i64 dst 1) (wrapping-add-i64 src 1) (wrapping-sub-u32 n 1)

cleanup-srv: forall r. Var r TlsH1SrvConn -> [IO, Mut r, MVar] Unit
cleanup-srv v = case var-read v of
  SrvIdle -> ()
  SrvHs fd _ -> do
    _ <- darwin-close-fd fd
    var-write v SrvIdle
  SrvEst fd fast _ _ -> do
    _ <- tls-fast-conn-destroy fast
    _ <- darwin-close-fd fd
    var-write v SrvIdle

bytes-to-str: Bytes -> String
bytes-to-str b = case string-from-bytes b of
  Some s -> s
  None -> ""

str-eq: String -> String -> Bool
str-eq a b = eq-i64 (string-compare a b) 0

run-v4-loop: forall r. HttpClient -> TlsConfig -> String -> ( [IO, Mut r, MVar] Unit) -> U32 -> U32
  -> [IO r, IO, Mut r, MVar] Bool
run-v4-loop hc cli-tls url tick i n =
  if ge-u32 i n then True
  else
    case http-client-fetch-url-coop hc (Some cli-tls) "GET" url Nil None tick True of
      Err _ -> False
      Ok resp ->
        let expect-reused = gt-u32 i 0 in
        if ne-u16 resp.cresp-status 200 then False
        else if resp.cresp-reused-conn /= expect-reused then False
        else if not (str-eq (bytes-to-str resp.cresp-body) "https-h1-ok") then False
        else run-v4-loop hc cli-tls url tick (wrapping-add-u32 i 1) n

run-v6-loop: forall r. HttpClient -> TlsConfig -> String -> ( [IO, Mut r, MVar] Unit) -> U32 -> U32
  -> [IO r, IO, Mut r, MVar] Bool
run-v6-loop hc cli-tls url tick i n =
  if ge-u32 i n then True
  else
    case http-client-fetch-url-coop hc (Some cli-tls) "GET" url Nil None tick True of
      Err _ -> False
      Ok resp ->
        let expect-reused = gt-u32 i 0 in
        if ne-u16 resp.cresp-status 200 then False
        else if resp.cresp-reused-conn /= expect-reused then False
        else if not (str-eq (bytes-to-str resp.cresp-body) "https-v6-ok") then False
        else run-v6-loop hc cli-tls url tick (wrapping-add-u32 i 1) n

run-test: forall r. [IO r, IO, Mut r, MVar] Int
run-test =
  let root-pem = string-to-bytes __ED_ROOT__ in
  let chain-pem = string-to-bytes __ED_CHAIN__ in
  let key-pem = string-to-bytes __ED_KEY__ in
  case cert-pool-append-pem cert-pool-new root-pem of
    (roots, _) -> case tls-load-x509-key-pair chain-pem key-pem of
      Err _ -> 10
      Ok cert ->
        let srv-cfg = tls-config-with-alpn ["http/1.1"] (tls-config-with-certificate cert tls-config-default) in
        let cli-tls = tls-config-with-now __VALID_NOW__ (tls-config-with-roots roots tls-config-default) in
        let cli-tls-v6 = tls-config-with-server-name "localhost" cli-tls in
        case darwin-tcp-listen-reuseport 0 16 of
          Err _ -> 11
          Ok (lfd4, port4) ->
            case darwin-tcp-listen-reuseport-v6 0 16 of
              Err _ -> do
                _ <- darwin-close-fd lfd4
                12
              Ok (lfd6, port6) ->
                let ccfg = http-client-config-with-alpn-h2 False
                             (http-client-config-with-ssrf (ssrf-policy-allow-loopback ())
                               (http-client-config-default ())) in
                case http-client-new ccfg of
                  Err _ -> do
                    _ <- darwin-close-fd lfd4
                    _ <- darwin-close-fd lfd6
                    13
                  Ok hc -> do
                    sbuf4 <- engine-dma-alloc 65536 4096
                    sbuf6 <- engine-dma-alloc 65536 4096
                    v-conn4 <- var-new SrvIdle
                    v-acc4 <- var-new (0: U32)
                    v-reqs4 <- var-new (0: U32)
                    v-conn6 <- var-new SrvIdle
                    v-acc6 <- var-new (0: U32)
                    v-reqs6 <- var-new (0: U32)
                    let resp4 = "HTTP/1.1 200 OK\r\nContent-Length: 11\r\nConnection: keep-alive\r\n\r\nhttps-h1-ok"
                    let resp6 = "HTTP/1.1 200 OK\r\nContent-Length: 11\r\nConnection: keep-alive\r\n\r\nhttps-v6-ok"
                    let tick4 = (\_ -> srv-tick lfd4 srv-cfg (wrapping-u64-to-i64 sbuf4) resp4 v-conn4 v-acc4 v-reqs4)
                    let tick6 = (\_ -> srv-tick lfd6 srv-cfg (wrapping-u64-to-i64 sbuf6) resp6 v-conn6 v-acc6 v-reqs6)
                    let url4 = string-concat "https://localhost:" (string-concat (string-from-u64 (u16-to-u64 port4)) "/ping")
                    let url6 = string-concat "https://[::1]:" (string-concat (string-from-u64 (u16-to-u64 port6)) "/v6")

                    -- 1. 20 keep-alive HTTPS requests over IPv4 (`localhost` DNS -> 127.0.0.1)
                    ok20 <- run-v4-loop hc cli-tls url4 tick4 0 20
                    tst1 <- http-client-tls-stats hc
                    cst1 <- http-client-stats hc
                    -- 2. 5 keep-alive HTTPS requests over IPv6 (`https://[::1]:port6/v6`)
                    okv6 <- run-v6-loop hc cli-tls-v6 url6 tick6 0 5
                    tst2 <- http-client-tls-stats hc
                    cst2 <- http-client-stats hc

                    acc4 <- var-read v-acc4
                    reqs4 <- var-read v-reqs4
                    acc6 <- var-read v-acc6
                    reqs6 <- var-read v-reqs6

                    _ <- http-client-destroy hc
                    _ <- cleanup-srv v-conn4
                    _ <- cleanup-srv v-conn6
                    _ <- engine-dma-free sbuf4 65536
                    _ <- engine-dma-free sbuf6 65536
                    _ <- darwin-close-fd lfd4
                    _ <- darwin-close-fd lfd6

                    if not ok20 then 20
                      else if ne-u64 tst1.ctls-stat-handshakes 1 then 21
                      else if ne-u64 tst1.ctls-stat-pool-hits 19 then 22
                      else if ne-u64 tst1.ctls-stat-h1-conns 1 then 23
                      else if ne-u64 tst1.ctls-stat-h2-conns 0 then 24
                      else if ne-u64 cst1.cs-h1-requests 20 then 25
                      else if ne-u32 acc4 1 || ne-u32 reqs4 20 then 26
                      else if not okv6 then 27
                      else if ne-u64 tst2.ctls-stat-handshakes 2 then 28
                      else if ne-u64 tst2.ctls-stat-pool-hits 23 then 29
                      else if ne-u64 cst2.cs-requests-total 25 then 30
                      else if ne-u32 acc6 1 || ne-u32 reqs6 5 then 31
                      else 0

main: [IO r, IO, Mut r, MVar] Int
main = run-test
"#,
    );
    build_and_run_leak_checked("https-h1-keepalive-v4-v6", &src, 0);
}

// =========================================================================
// Test 2: Live Loopback HTTPS + ALPN `h2` HTTP/2 Auto-Dispatch & Multiplexing
//   - TLS 1.3 server negotiating ALPN `"h2"` + `Net.Http.V2.Conn` over
//     `Net.Tls.Fast` <-> `Net.Http.Client` auto-selecting HTTP/2 from ALPN
//     via `http-client-fetch-url-coop` (pooled reuse) AND concurrently
//     multiplexing 4 streams (`1, 3, 5, 7`) over ONE `ClientTlsConn`!
// =========================================================================

#[test]
fn https_alpn_h2_auto_dispatch_and_multiplexing_over_tls_fast() {
    let src = inject_ed25519(
        r#"
import crypto/tls
import crypto/x509
import data/bool
import data/bytes
import data/list
import data/machine
import data/mutable/var
import data/nat
import data/option
import data/result
import data/string
import engine/reactor/darwin
import engine/types
import net/http/client
import net/http/client/policy
import net/http/hpack/codec
import net/http/types
import net/http/v2/conn
import net/tls/fast
import prim/atomic

foreign import ccall "usleep" c-usleep: U32 -> [IO] I32

-- TLS 1.3 + ALPN h2 + Net.Http.V2.Conn server connection state
data TlsH2SrvConn
  | H2SrvIdle: TlsH2SrvConn
  | H2SrvHs: Fd -> TlsFastHandshake -> TlsH2SrvConn
  | H2SrvEst: Fd -> TlsFastConn -> H2Conn -> U32 -> U32 -> TlsH2SrvConn

make-entropy: U8 -> Bytes
make-entropy seed =
  let b = bytes-new 64 in
  let _ = fill-ent b 0 64 seed in
  b

fill-ent: Bytes -> Nat -> Nat -> U8 -> Unit
fill-ent b i n seed =
  if i >= n then ()
  else if i < bytes-len b then
    let _ = bytes-set-u8 b i (wrapping-add-u8 (wrapping-i64-to-u8 (nat-to-i64 i)) seed) in
    fill-ent b (i + 1) n seed
  else ()

copy-bytes-to-dma: Bytes -> Nat -> I64 -> Nat -> [MVar] Unit
copy-bytes-to-dma src i dst n =
  if i >= n then ()
  else if i < bytes-len src then do
    _ <- raw-store-u8 (wrapping-add-i64 dst (nat-to-i64 i)) (bytes-get-u8 src i)
    copy-bytes-to-dma src (i + 1) dst n
  else ()

copy-str-to-dma: String -> I64 -> [MVar] U32
copy-str-to-dma s dst = do
  let b = string-to-bytes s
  let n = bytes-len b
  _ <- copy-bytes-to-dma b 0 dst n
  wrapping-i64-to-u32 (bytes-len-i64 b)

dma-to-bytes: I64 -> U32 -> [MVar] Bytes
dma-to-bytes src len = do
  let n = u32-to-nat len
  let b = bytes-new n
  _ <- copy-dma-loop src b 0 n
  b

copy-dma-loop: I64 -> Bytes -> Nat -> Nat -> [MVar] Unit
copy-dma-loop src dst i n =
  if i >= n then ()
  else if i < bytes-len dst then do
    v <- raw-load-u8 (wrapping-add-i64 src (nat-to-i64 i))
    let _ = bytes-set-u8 dst i v
    copy-dma-loop src dst (i + 1) n
  else ()

copy-dma-raw: I64 -> I64 -> U32 -> [MVar] Unit
copy-dma-raw dst src n =
  if eq-u32 n 0 then ()
  else do
    v <- raw-load-u8 src
    _ <- raw-store-u8 dst v
    copy-dma-raw (wrapping-add-i64 dst 1) (wrapping-add-i64 src 1) (wrapping-sub-u32 n 1)

shift-left: I64 -> U32 -> U32 -> U32 -> [MVar] Unit
shift-left buf i skip rem =
  if ge-u32 i rem then ()
  else do
    v <- raw-load-u8 (wrapping-add-i64 buf (u32-to-i64 (wrapping-add-u32 skip i)))
    _ <- raw-store-u8 (wrapping-add-i64 buf (u32-to-i64 i)) v
    shift-left buf (wrapping-add-u32 i 1) skip rem

send-all-nb: Fd -> I64 -> U32 -> U32 -> [IO, MVar] Unit
send-all-nb fd addr off len =
  if ge-u32 off len then ()
  else do
    nw <- darwin-send-dma fd (wrapping-add-i64 addr (u32-to-i64 off)) (wrapping-sub-u32 len off)
    if gt-i32 nw 0 then send-all-nb fd addr (wrapping-add-u32 off (wrapping-i32-to-u32 nw)) len
      else ()

seal-and-send-h2: Fd -> TlsFastConn -> I64 -> I64 -> U32 -> [IO, MVar] Unit
seal-and-send-h2 fd fast tx-wire h2-tx h2-len =
  if eq-u32 h2-len 0 then ()
  else do
    let take = if lt-u32 h2-len 16384 then h2-len else 16384
    _ <- copy-dma-raw (wrapping-add-i64 tx-wire 5) h2-tx take
    wlen <- tls-fast-conn-seal-in-place fast tx-wire take 23
    _ <- if gt-u32 wlen 0 then send-all-nb fd tx-wire 0 wlen else ()
    if gt-u32 h2-len take then
      seal-and-send-h2 fd fast tx-wire (wrapping-add-i64 h2-tx (u32-to-i64 take)) (wrapping-sub-u32 h2-len take)
      else ()

data SrvDecRes = {
  sdr-wlen: U32,
  sdr-plen: U32,
  sdr-closed: Bool,
  sdr-pad: U32,

}
data H2FeedRes = {
  hfr-off: U32,
  hfr-tx: U32,
  hfr-p1: U32,
  hfr-p2: U32,

}
srv-decrypt-loop: TlsFastConn -> I64 -> I64 -> U32 -> U32 -> [MVar] SrvDecRes
srv-decrypt-loop fast rx-wire rx-plain wlen plen =
  if lt-u32 wlen 5 then SrvDecRes wlen plen False 0
  else do
    b3 <- raw-load-u8 (wrapping-add-i64 rx-wire 3)
    b4 <- raw-load-u8 (wrapping-add-i64 rx-wire 4)
    let rlen = bit-or-u32 (wrapping-shl-u32 (u8-to-u32 b3) 8) (u8-to-u32 b4)
    let tot = wrapping-add-u32 rlen 5
    case lt-u32 wlen tot of
      True -> SrvDecRes wlen plen False 0
      False -> do
        rec <- tls-fast-conn-open-in-place fast rx-wire tot
        let rem = wrapping-sub-u32 wlen tot
        if not (tls-fast-record-ok rec) then SrvDecRes 0 plen True 0
          else if eq-u8 rec.rec-inner-type 21 then SrvDecRes 0 plen True 0
          else do
            let pay-len = if eq-u8 rec.rec-inner-type 23 then rec.rec-payload-len else 0
            _ <- copy-dma-raw (wrapping-add-i64 rx-plain (u32-to-i64 plen)) rec.rec-addr pay-len
            _ <- if gt-u32 rem 0 then shift-left rx-wire 0 tot rem else ()
            srv-decrypt-loop fast rx-wire rx-plain rem (wrapping-add-u32 plen pay-len)

-- Find `:path` header value in decoded H2 request headers and return its 2nd byte (e.g. 'a','b','c','h').
find-path-tag: I64 -> I64 -> U32 -> U32 -> [MVar] U8
find-path-tag hdrs-addr text-addr i cnt =
  if ge-u32 i cnt then 0
  else do
    h <- hpack-header-read-at hdrs-addr i
    if eq-u8 h.hh-known hdr-path && ge-u32 h.hh-val-len 2 then
      raw-load-u8 (wrapping-add-i64 text-addr (u32-to-i64 (wrapping-add-u32 h.hh-val-off 1)))
      else find-path-tag hdrs-addr text-addr (wrapping-add-u32 i 1) cnt

-- Feed all received decrypted H2 bytes into server `H2Conn`, emitting responses into `h2-tx`.
h2-srv-feed-loop: H2Conn -> I64 -> U32 -> U32 -> I64 -> U32 -> I64 -> [MVar] H2FeedRes
h2-srv-feed-loop h2 rx-plain rx-off rx-len h2-tx tx-pos body-tmp =
  if ge-u32 rx-off rx-len then H2FeedRes rx-off tx-pos 0 0
  else do
    fr <- h2-conn-feed h2 rx-plain rx-off rx-len h2-tx tx-pos 20480
    if eq-u32 fr.fr-status h2-feed-need-more then H2FeedRes rx-off fr.fr-tx-pos 0 0
      else if eq-u32 fr.fr-status h2-feed-error || eq-u32 fr.fr-status h2-feed-goaway then H2FeedRes rx-len fr.fr-tx-pos 0 0
      else do
        let next-off = wrapping-add-u32 rx-off fr.fr-consumed
        tx-after <- (
          case eq-u32 fr.fr-status h2-feed-headers-ready of
            True -> do
              cnt <- h2-conn-decoded-hdr-count h2
              tag <- find-path-tag (h2-conn-decoded-hdrs-addr h2) (h2-conn-decoded-text-addr h2) 0 cnt
              let body-s = (
                if eq-u8 tag 97 then "stream-alpha"
                else if eq-u8 tag 98 then "stream-beta"
                else if eq-u8 tag 103 then "stream-gamma"
                else "h2-over-tls-fast")
              blen <- copy-str-to-dma body-s body-tmp
              wr <- h2-conn-send-response h2 fr.fr-stream-id 200 body-tmp blen h2-tx fr.fr-tx-pos 20480
              wr.wr-tx-pos
            False -> fr.fr-tx-pos)
        if eq-u32 fr.fr-consumed 0 then H2FeedRes next-off tx-after 0 0
          else h2-srv-feed-loop h2 rx-plain next-off rx-len h2-tx tx-after body-tmp

-- `buf` layout (98304B):
--   +0..+20479     : rx-wire (20480B)
--   +20480..+40959 : rx-plain (20480B)
--   +40960..+61439 : tx-wire (20480B)
--   +61440..+81919 : h2-tx (20480B)
--   +81920..+82431 : body-tmp (512B)
h2-srv-tick: forall r. Fd -> TlsConfig -> I64 -> Var r TlsH2SrvConn -> Var r U32 -> [IO, Mut r, MVar] Unit
h2-srv-tick lfd srv-cfg buf v-conn v-acc = do
  let rx-wire = buf
  let rx-plain = wrapping-add-i64 buf 20480
  let tx-wire = wrapping-add-i64 buf 40960
  let h2-tx = wrapping-add-i64 buf 61440
  let body-tmp = wrapping-add-i64 buf 81920
  st <- var-read v-conn
  case st of
    H2SrvIdle -> do
      acc-res <- darwin-tcp-accept-nonblock lfd
      case acc-res of
        Err _ -> ()
        Ok cfd -> do
          prev-acc <- var-read v-acc
          let nacc = wrapping-add-u32 prev-acc 1
          _ <- var-write v-acc nacc
          case tls-fast-server-new srv-cfg (make-entropy (wrapping-add-u8 88 (wrapping-u32-to-u8 nacc))) of
            Err _ -> do
              _ <- darwin-close-fd cfd
              ()
            Ok hs ->
              var-write v-conn (H2SrvHs cfd hs)
    H2SrvHs cfd hs -> do
      nr <- darwin-recv-dma cfd rx-wire 16384
      case gt-i32 nr 0 of
        True -> do
          chunk <- dma-to-bytes rx-wire (wrapping-i32-to-u32 nr)
          case tls-fast-server-feed hs chunk of
            Err _ -> do
              _ <- darwin-close-fd cfd
              var-write v-conn H2SrvIdle
            Ok (hs2, wire-out, app-out, _) -> do
              let wlen = wrapping-i64-to-u32 (bytes-len-i64 wire-out)
              _ <- if gt-u32 wlen 0 then send-all-nb cfd (bytes-data wire-out) 0 wlen else ()
              let _kw = bytes-len wire-out
              case tls-fast-server-handshake-complete hs2 of
                True -> do
                  fast <- tls-fast-server-handoff hs2
                  h2 <- h2-conn-new h2-role-server 32
                  case tls-fast-conn-is-valid fast && h2-conn-valid h2 of
                    True -> do
                      wr0 <- h2-conn-write-initial-settings h2 h2-tx 0 20480
                      _ <- seal-and-send-h2 cfd fast tx-wire h2-tx wr0
                      let alen = wrapping-i64-to-u32 (bytes-len-i64 app-out)
                      _ <- if gt-u32 alen 0 then copy-bytes-to-dma app-out 0 rx-plain (u32-to-nat alen) else ()
                      var-write v-conn (H2SrvEst cfd fast h2 0 alen)
                    False -> do
                      _ <- if h2-conn-valid h2 then h2-conn-destroy h2 else ()
                      _ <- (case tls-fast-conn-is-valid fast of
                        True -> do
                          _ <- tls-fast-conn-destroy fast
                          ()
                        False -> ())
                      _ <- darwin-close-fd cfd
                      var-write v-conn H2SrvIdle
                False ->
                  var-write v-conn (H2SrvHs cfd hs2)
        False ->
          if eq-i32 nr 0 then do
            _ <- darwin-close-fd cfd
            var-write v-conn H2SrvIdle
          else ()
    H2SrvEst cfd fast h2 wlen0 plen0 -> do
      nr <- darwin-recv-dma cfd (wrapping-add-i64 rx-wire (u32-to-i64 wlen0)) (saturating-sub-u32 20480 wlen0)
      case eq-i32 nr 0 of
        True -> do
          _ <- h2-conn-destroy h2
          _ <- tls-fast-conn-destroy fast
          _ <- darwin-close-fd cfd
          var-write v-conn H2SrvIdle
        False -> do
          let wlen1 = if gt-i32 nr 0 then wrapping-add-u32 wlen0 (wrapping-i32-to-u32 nr) else wlen0
          dres <- srv-decrypt-loop fast rx-wire rx-plain wlen1 plen0
          let wlen2 = dres.sdr-wlen
          let plen2 = dres.sdr-plen
          case dres.sdr-closed of
            True -> do
              _ <- h2-conn-destroy h2
              _ <- tls-fast-conn-destroy fast
              _ <- darwin-close-fd cfd
              var-write v-conn H2SrvIdle
            False ->
              case gt-u32 plen2 0 of
                True -> do
                  fres <- h2-srv-feed-loop h2 rx-plain 0 plen2 h2-tx 0 body-tmp
                  let consumed = fres.hfr-off
                  let tx-len = fres.hfr-tx
                  _ <- if gt-u32 tx-len 0 then seal-and-send-h2 cfd fast tx-wire h2-tx tx-len else ()
                  let rem = saturating-sub-u32 plen2 consumed
                  _ <- if gt-u32 consumed 0 && gt-u32 rem 0 then shift-left rx-plain 0 consumed rem else ()
                  var-write v-conn (H2SrvEst cfd fast h2 wlen2 rem)
                False ->
                  var-write v-conn (H2SrvEst cfd fast h2 wlen2 plen2)

cleanup-h2-srv: forall r. Var r TlsH2SrvConn -> [IO, Mut r, MVar] Unit
cleanup-h2-srv v = do
  st <- var-read v
  case st of
    H2SrvIdle -> ()
    H2SrvHs fd _ -> do
      _ <- darwin-close-fd fd
      var-write v H2SrvIdle
    H2SrvEst fd fast h2 _ _ -> do
      _ <- h2-conn-destroy h2
      _ <- tls-fast-conn-destroy fast
      _ <- darwin-close-fd fd
      var-write v H2SrvIdle

bytes-to-str: Bytes -> String
bytes-to-str b = case string-from-bytes b of Some s -> s; None -> ""

str-eq: String -> String -> Bool
str-eq a b = eq-i64 (string-compare a b) 0

dma-eq-str: I64 -> U32 -> String -> [MVar] Bool
dma-eq-str addr len s = do
  b <- dma-to-bytes addr len
  str-eq (bytes-to-str b) s

run-auto-h2-loop: forall r. HttpClient -> TlsConfig -> String -> ( [IO, Mut r, MVar] Unit) -> U32 -> U32
  -> [IO r, IO, Mut r, MVar] Bool
run-auto-h2-loop hc cli-tls url tick i n =
  if ge-u32 i n then True
  else do
    res <- http-client-fetch-url-coop hc (Some cli-tls) "GET" url Nil None tick True
    case res of
      Err _ -> False
      Ok resp -> do
        let expect-reused = gt-u32 i 0
        if ne-u16 resp.cresp-status 200 then False
          else if resp.cresp-reused-conn /= expect-reused then False
          else if not (str-eq (bytes-to-str resp.cresp-body) "h2-over-tls-fast") then False
          else run-auto-h2-loop hc cli-tls url tick (wrapping-add-u32 i 1) n

pump-mux-four: forall r.
     HttpClient -> ClientH2Conn -> ClientTlsConn
  -> ( [IO, Mut r, MVar] Unit) -> U32
  -> [IO, Mut r, MVar] I32
pump-mux-four hc h2c ctls tick tries = do
  _ <- tick ()
  done <- http-client-h2-poll-tls hc h2c ctls
  if ge-i32 done 4 || eq-u32 tries 0 then done
    else do
      _ <- c-usleep 300
      pump-mux-four hc h2c ctls tick (wrapping-sub-u32 tries 1)

run-test: forall r. [IO r, IO, Mut r, MVar] Int
run-test = do
  let root-pem = string-to-bytes __ED_ROOT__
  let chain-pem = string-to-bytes __ED_CHAIN__
  let key-pem = string-to-bytes __ED_KEY__
  case cert-pool-append-pem cert-pool-new root-pem of
    (roots, _) -> case tls-load-x509-key-pair chain-pem key-pem of
      Err _ -> 10
      Ok cert -> do
        let srv-cfg = tls-config-with-alpn ["h2", "http/1.1"] (tls-config-with-certificate cert tls-config-default)
        let cli-tls = tls-config-with-now __VALID_NOW__ (tls-config-with-roots roots tls-config-default)
        l1 <- darwin-tcp-listen-reuseport 0 16
        case l1 of
          Err _ -> 11
          Ok (lfd1, port1) -> do
            l2 <- darwin-tcp-listen-reuseport 0 16
            case l2 of
              Err _ -> do
                _ <- darwin-close-fd lfd1
                12
              Ok (lfd2, port2) -> do
                let ccfg = http-client-config-with-alpn-h2 True
                             (http-client-config-with-ssrf (ssrf-policy-allow-loopback ())
                               (http-client-config-default ()))
                hc-res <- http-client-new ccfg
                case hc-res of
                  Err _ -> do
                    _ <- darwin-close-fd lfd1
                    _ <- darwin-close-fd lfd2
                    13
                  Ok hc -> do
                    sbuf1 <- engine-dma-alloc 98304 4096
                    sbuf2 <- engine-dma-alloc 98304 4096
                    v-c1 <- var-new H2SrvIdle
                    v-a1 <- var-new (0: U32)
                    v-c2 <- var-new H2SrvIdle
                    v-a2 <- var-new (0: U32)
                    let tick1 = (\_ -> h2-srv-tick lfd1 srv-cfg (wrapping-u64-to-i64 sbuf1) v-c1 v-a1)
                    let tick2 = (\_ -> h2-srv-tick lfd2 srv-cfg (wrapping-u64-to-i64 sbuf2) v-c2 v-a2)

                    -- Part A: Automatic ALPN `h2` upgrade + pooled reuse via `http-client-fetch-url-coop`
                    let url1 = string-concat "https://127.0.0.1:" (string-concat (string-from-u64 (u16-to-u64 port1)) "/h2-auto")
                    ok-auto <- run-auto-h2-loop hc cli-tls url1 tick1 0 4
                    tst1 <- http-client-tls-stats hc
                    cst1 <- http-client-stats hc

                    -- Part B: Explicit 4-stream concurrent HTTP/2 multiplexing over ONE TLS 1.3 Net.Tls.Fast channel
                    ok-mux <- (do
                      conn-res <- http-client-tls-connect-coop hc (Some cli-tls) ipv4-loopback port2 "127.0.0.1" tick2 True
                      case conn-res of
                        Err _ -> False
                        Ok ctls -> do
                          alpn-name <- http-client-tls-alpn-name ctls
                          let alpn-ok = eq-u8 (http-client-tls-alpn-proto ctls) client-proto-h2
                                          && str-eq alpn-name "h2"
                          wrap-res <- http-client-tls-wrap-h2 hc ctls
                          case wrap-res of
                            Err _ -> do
                              _ <- http-client-tls-close ctls
                              False
                            Ok h2c -> do
                              tmp <- engine-dma-alloc 4096 4096
                              let tb = wrapping-u64-to-i64 tmp
                              sch-len <- copy-str-to-dma "https" tb
                              let auth-b = wrapping-add-i64 tb 64
                              auth-len <- copy-str-to-dma "127.0.0.1" auth-b
                              let p1 = wrapping-add-i64 tb 128
                              p1-len <- copy-str-to-dma "/alpha" p1
                              let p2 = wrapping-add-i64 tb 192
                              p2-len <- copy-str-to-dma "/beta" p2
                              let p3 = wrapping-add-i64 tb 256
                              p3-len <- copy-str-to-dma "/gamma" p3
                              let p4 = wrapping-add-i64 tb 320
                              p4-len <- copy-str-to-dma "/h2" p4
                              -- Queue all 4 streams concurrently (odd IDs 1, 3, 5, 7) BEFORE polling!
                              s1 <- http-client-h2-send-request hc h2c method-code-get tb sch-len auth-b auth-len p1 p1-len 0 0 0 0 0 0
                              s2 <- http-client-h2-send-request hc h2c method-code-get tb sch-len auth-b auth-len p2 p2-len 0 0 0 0 0 0
                              s3 <- http-client-h2-send-request hc h2c method-code-get tb sch-len auth-b auth-len p3 p3-len 0 0 0 0 0 0
                              s4 <- http-client-h2-send-request hc h2c method-code-get tb sch-len auth-b auth-len p4 p4-len 0 0 0 0 0 0
                              done <- pump-mux-four hc h2c ctls tick2 200
                              r1 <- http-client-h2-stream-result h2c s1
                              r2 <- http-client-h2-stream-result h2c s2
                              r3 <- http-client-h2-stream-result h2c s3
                              r4 <- http-client-h2-stream-result h2c s4
                              ok <- (
                                alpn-ok
                                  && eq-u32 s1 1 && eq-u32 s2 3 && eq-u32 s3 5 && eq-u32 s4 7
                                  && ge-i32 done 4
                                  && ne-u8 r1.h2sr-done 0 && eq-u16 r1.h2sr-status 200 && dma-eq-str r1.h2sr-body-addr r1.h2sr-body-len "stream-alpha"
                                  && ne-u8 r2.h2sr-done 0 && eq-u16 r2.h2sr-status 200 && dma-eq-str r2.h2sr-body-addr r2.h2sr-body-len "stream-beta"
                                  && ne-u8 r3.h2sr-done 0 && eq-u16 r3.h2sr-status 200 && dma-eq-str r3.h2sr-body-addr r3.h2sr-body-len "stream-gamma"
                                  && ne-u8 r4.h2sr-done 0 && eq-u16 r4.h2sr-status 200 && dma-eq-str r4.h2sr-body-addr r4.h2sr-body-len "h2-over-tls-fast")
                              _ <- engine-dma-free tmp 4096
                              _ <- http-client-h2-destroy h2c False
                              _ <- http-client-tls-close ctls
                              ok)

                    cst2 <- http-client-stats hc
                    acc1 <- var-read v-a1
                    acc2 <- var-read v-a2

                    _ <- http-client-destroy hc
                    _ <- cleanup-h2-srv v-c1
                    _ <- cleanup-h2-srv v-c2
                    _ <- engine-dma-free sbuf1 98304
                    _ <- engine-dma-free sbuf2 98304
                    _ <- darwin-close-fd lfd1
                    _ <- darwin-close-fd lfd2

                    if not ok-auto then 20
                      else if ne-u64 tst1.ctls-stat-handshakes 1 then 21
                      else if ne-u64 tst1.ctls-stat-h2-conns 1 then 22
                      else if ne-u64 tst1.ctls-stat-pool-hits 3 then 23
                      else if ne-u64 cst1.cs-h2-requests 4 then 24
                      else if ne-u64 cst1.cs-h1-requests 0 then 25
                      else if ne-u32 acc1 1 then 26
                      else if not ok-mux then 27
                      else if ne-u64 cst2.cs-h2-requests 8 then 28
                      else if ne-u32 acc2 1 then 29
                      else 0

main: [IO r, IO, Mut r, MVar] Int
main = run-test
"#,
    );
    build_and_run_leak_checked("https-alpn-h2-multiplex", &src, 0);
}

// =========================================================================
// Test 3: HTTPS Security Suite
//   1. `https:// -> http://` redirect downgrade blocked (never hits plain HTTP!)
//   2. Cross-origin `Authorization` & `Cookie` stripped on HTTPS redirect
//   3. Dual-stack IPv4 & IPv6 SSRF guard (literal + multi-record DNS validation)
//   4. Strict SNI / origin TLS pool isolation (NEVER reuses another SNI's session!)
// =========================================================================

#[test]
fn https_security_downgrade_auth_strip_ssrf_v4_v6_and_sni_pool_isolation() {
    let src = inject_ed25519(
        r#"
import crypto/tls
import crypto/x509
import data/bool
import data/bytes
import data/list
import data/machine
import data/mutable/var
import data/nat
import data/option
import data/result
import data/string
import engine/reactor/darwin
import engine/types
import net/http/client
import net/http/client/policy
import net/tls/fast
import prim/atomic

data TlsSlotState
  | SlotIdle: TlsSlotState
  | SlotHs: Fd -> TlsFastHandshake -> TlsSlotState
  | SlotEst: Fd -> TlsFastConn -> String -> U32 -> U32 -> TlsSlotState

make-entropy: U8 -> Bytes
make-entropy seed =
  let b = bytes-new 64 in
  let _ = fill-ent b 0 64 seed in
  b

fill-ent: Bytes -> Nat -> Nat -> U8 -> Unit
fill-ent b i n seed =
  if i >= n then ()
  else if i < bytes-len b then
    let _ = bytes-set-u8 b i (wrapping-add-u8 (wrapping-i64-to-u8 (nat-to-i64 i)) seed) in
    fill-ent b (i + 1) n seed
  else ()

copy-bytes-to-dma: Bytes -> Nat -> I64 -> Nat -> [MVar] Unit
copy-bytes-to-dma src i dst n =
  if i >= n then ()
  else if i < bytes-len src then do
    _ <- raw-store-u8 (wrapping-add-i64 dst (nat-to-i64 i)) (bytes-get-u8 src i)
    copy-bytes-to-dma src (i + 1) dst n
  else ()

copy-str-to-dma: String -> I64 -> [MVar] U32
copy-str-to-dma s dst = do
  let b = string-to-bytes s
  let n = bytes-len b
  _ <- copy-bytes-to-dma b 0 dst n
  wrapping-i64-to-u32 (bytes-len-i64 b)

dma-to-bytes: I64 -> U32 -> [MVar] Bytes
dma-to-bytes src len = do
  let n = u32-to-nat len
  let b = bytes-new n
  _ <- copy-dma-loop src b 0 n
  b

copy-dma-loop: I64 -> Bytes -> Nat -> Nat -> [MVar] Unit
copy-dma-loop src dst i n =
  if i >= n then ()
  else if i < bytes-len dst then do
    v <- raw-load-u8 (wrapping-add-i64 src (nat-to-i64 i))
    let _ = bytes-set-u8 dst i v
    copy-dma-loop src dst (i + 1) n
  else ()

copy-dma-raw: I64 -> I64 -> U32 -> [MVar] Unit
copy-dma-raw dst src n =
  if eq-u32 n 0 then ()
  else do
    v <- raw-load-u8 src
    _ <- raw-store-u8 dst v
    copy-dma-raw (wrapping-add-i64 dst 1) (wrapping-add-i64 src 1) (wrapping-sub-u32 n 1)

shift-left: I64 -> U32 -> U32 -> U32 -> [MVar] Unit
shift-left buf i skip rem =
  if ge-u32 i rem then ()
  else do
    v <- raw-load-u8 (wrapping-add-i64 buf (u32-to-i64 (wrapping-add-u32 skip i)))
    _ <- raw-store-u8 (wrapping-add-i64 buf (u32-to-i64 i)) v
    shift-left buf (wrapping-add-u32 i 1) skip rem

find-hdr-end: I64 -> U32 -> U32 -> [MVar] U32
find-hdr-end buf i len =
  if ge-u32 (wrapping-add-u32 i 3) len then 0
  else do
    b0 <- raw-load-u8 (wrapping-add-i64 buf (u32-to-i64 i))
    b1 <- raw-load-u8 (wrapping-add-i64 buf (u32-to-i64 (wrapping-add-u32 i 1)))
    b2 <- raw-load-u8 (wrapping-add-i64 buf (u32-to-i64 (wrapping-add-u32 i 2)))
    b3 <- raw-load-u8 (wrapping-add-i64 buf (u32-to-i64 (wrapping-add-u32 i 3)))
    if eq-u8 b0 13 && eq-u8 b1 10 && eq-u8 b2 13 && eq-u8 b3 10 then
      wrapping-add-u32 i 4
      else find-hdr-end buf (wrapping-add-u32 i 1) len

send-all-nb: Fd -> I64 -> U32 -> U32 -> [IO, MVar] Unit
send-all-nb fd addr off len =
  if ge-u32 off len then ()
  else do
    nw <- darwin-send-dma fd (wrapping-add-i64 addr (u32-to-i64 off)) (wrapping-sub-u32 len off)
    if gt-i32 nw 0 then send-all-nb fd addr (wrapping-add-u32 off (wrapping-i32-to-u32 nw)) len
      else ()

data SrvDecRes = {
  sdr-wlen: U32,
  sdr-plen: U32,
  sdr-closed: Bool,
  sdr-pad: U32,

}
srv-decrypt-loop: TlsFastConn -> I64 -> I64 -> U32 -> U32 -> [MVar] SrvDecRes
srv-decrypt-loop fast rx-wire rx-plain wlen plen =
  if lt-u32 wlen 5 then SrvDecRes wlen plen False 0
  else do
    b3 <- raw-load-u8 (wrapping-add-i64 rx-wire 3)
    b4 <- raw-load-u8 (wrapping-add-i64 rx-wire 4)
    let rlen = bit-or-u32 (wrapping-shl-u32 (u8-to-u32 b3) 8) (u8-to-u32 b4)
    let tot = wrapping-add-u32 rlen 5
    case lt-u32 wlen tot of
      True -> SrvDecRes wlen plen False 0
      False -> do
        rec <- tls-fast-conn-open-in-place fast rx-wire tot
        let rem = wrapping-sub-u32 wlen tot
        if not (tls-fast-record-ok rec) then SrvDecRes 0 plen True 0
          else if eq-u8 rec.rec-inner-type 21 then SrvDecRes 0 plen True 0
          else do
            let pay-len = if eq-u8 rec.rec-inner-type 23 then rec.rec-payload-len else 0
            _ <- copy-dma-raw (wrapping-add-i64 rx-plain (u32-to-i64 plen)) rec.rec-addr pay-len
            _ <- if gt-u32 rem 0 then shift-left rx-wire 0 tot rem else ()
            srv-decrypt-loop fast rx-wire rx-plain rem (wrapping-add-u32 plen pay-len)

bytes-contains-str: Bytes -> String -> Bool
bytes-contains-str hay needle-s =
  let nb = string-to-bytes needle-s in
  let hlen = bytes-len hay in
  let nlen = bytes-len nb in
  if nlen == 0 then True
  else if hlen < nlen then False
  else bytes-find-loop hay nb 0 (hlen - nlen) nlen

bytes-find-loop: Bytes -> Bytes -> Nat -> Nat -> Nat -> Bool
bytes-find-loop hay nb pos lim nlen =
  if pos > lim then False
  else if bytes-match-at hay nb pos 0 nlen then True
  else bytes-find-loop hay nb (pos + 1) lim nlen

bytes-match-at: Bytes -> Bytes -> Nat -> Nat -> Nat -> Bool
bytes-match-at hay nb pos i nlen =
  if i >= nlen then True
  else if pos + i < bytes-len hay && i < bytes-len nb then
    if ne-u8 (bytes-get-u8 hay (pos + i)) (bytes-get-u8 nb i) then False
    else bytes-match-at hay nb pos (i + 1) nlen
  else False

bytes-to-str: Bytes -> String
bytes-to-str b = case string-from-bytes b of Some s -> s; None -> ""

str-eq: String -> String -> Bool
str-eq a b = eq-i64 (string-compare a b) 0

-- Tick a single TLS connection slot (allows 2 concurrent open TLS sessions for SNI isolation test!)
tick-slot: forall r.
     Fd -> TlsConfig -> I64 -> Var r TlsSlotState -> Var r U32
  -> (String -> Bytes -> [IO, Mut r, MVar] String)
  -> [IO, Mut r, MVar] Unit
tick-slot lfd srv-cfg buf v-slot v-acc responder = do
  let rx-wire = buf
  let rx-plain = wrapping-add-i64 buf 20480
  let tx-wire = wrapping-add-i64 buf 40960
  st <- var-read v-slot
  case st of
    SlotIdle -> do
      acc-res <- darwin-tcp-accept-nonblock lfd
      case acc-res of
        Err _ -> ()
        Ok cfd -> do
          prev-acc <- var-read v-acc
          let nacc = wrapping-add-u32 prev-acc 1
          _ <- var-write v-acc nacc
          case tls-fast-server-new srv-cfg (make-entropy (wrapping-add-u8 31 (wrapping-u32-to-u8 nacc))) of
            Err _ -> do
              _ <- darwin-close-fd cfd
              ()
            Ok hs -> var-write v-slot (SlotHs cfd hs)
    SlotHs cfd hs -> do
      nr <- darwin-recv-dma cfd rx-wire 16384
      case gt-i32 nr 0 of
        True -> do
          chunk <- dma-to-bytes rx-wire (wrapping-i32-to-u32 nr)
          case tls-fast-server-feed hs chunk of
            Err _ -> do
              _ <- darwin-close-fd cfd
              var-write v-slot SlotIdle
            Ok (hs2, wire-out, app-out, _) -> do
              let wlen = wrapping-i64-to-u32 (bytes-len-i64 wire-out)
              _ <- if gt-u32 wlen 0 then send-all-nb cfd (bytes-data wire-out) 0 wlen else ()
              let _kw = bytes-len wire-out
              case tls-fast-server-handshake-complete hs2 of
                True -> do
                  fast <- tls-fast-server-handoff hs2
                  let sni = tls-state-server-name (tls-fast-server-state hs2)
                  case tls-fast-conn-is-valid fast of
                    True -> do
                      let alen = wrapping-i64-to-u32 (bytes-len-i64 app-out)
                      _ <- if gt-u32 alen 0 then copy-bytes-to-dma app-out 0 rx-plain (u32-to-nat alen) else ()
                      var-write v-slot (SlotEst cfd fast sni 0 alen)
                    False -> do
                      _ <- darwin-close-fd cfd
                      var-write v-slot SlotIdle
                False -> var-write v-slot (SlotHs cfd hs2)
        False ->
          if eq-i32 nr 0 then do
            _ <- darwin-close-fd cfd
            var-write v-slot SlotIdle
          else ()
    SlotEst cfd fast sni wlen0 plen0 -> do
      nr <- darwin-recv-dma cfd (wrapping-add-i64 rx-wire (u32-to-i64 wlen0)) (saturating-sub-u32 20480 wlen0)
      case eq-i32 nr 0 of
        True -> do
          _ <- tls-fast-conn-destroy fast
          _ <- darwin-close-fd cfd
          var-write v-slot SlotIdle
        False -> do
          let wlen1 = if gt-i32 nr 0 then wrapping-add-u32 wlen0 (wrapping-i32-to-u32 nr) else wlen0
          dres <- srv-decrypt-loop fast rx-wire rx-plain wlen1 plen0
          let wlen2 = dres.sdr-wlen
          let plen2 = dres.sdr-plen
          case dres.sdr-closed of
            True -> do
              _ <- tls-fast-conn-destroy fast
              _ <- darwin-close-fd cfd
              var-write v-slot SlotIdle
            False -> do
              hend <- find-hdr-end rx-plain 0 plen2
              case gt-u32 hend 0 of
                True -> do
                  raw-req <- dma-to-bytes rx-plain hend
                  resp-s <- responder sni raw-req
                  rlen <- copy-str-to-dma resp-s (wrapping-add-i64 tx-wire 5)
                  tw <- tls-fast-conn-seal-in-place fast tx-wire rlen 23
                  _ <- if gt-u32 tw 0 then send-all-nb cfd tx-wire 0 tw else ()
                  let rem = saturating-sub-u32 plen2 hend
                  _ <- if gt-u32 rem 0 then shift-left rx-plain 0 hend rem else ()
                  var-write v-slot (SlotEst cfd fast sni wlen2 rem)
                False ->
                  var-write v-slot (SlotEst cfd fast sni wlen2 plen2)

cleanup-slot: forall r. Var r TlsSlotState -> [IO, Mut r, MVar] Unit
cleanup-slot v = do
  st <- var-read v
  case st of
    SlotIdle -> ()
    SlotHs fd _ -> do
      _ <- darwin-close-fd fd
      var-write v SlotIdle
    SlotEst fd fast _ _ _ -> do
      _ <- tls-fast-conn-destroy fast
      _ <- darwin-close-fd fd
      var-write v SlotIdle

is-err-code: Result U8 ClientResponse -> U8 -> Bool
is-err-code r want = case r of
  Err e -> eq-u8 e want
  Ok _ -> False

is-ip-err: Result U8 ClientIpAddr -> U8 -> Bool
is-ip-err r want = case r of
  Err e -> eq-u8 e want
  Ok _ -> False

run-test: forall r. [IO r, IO, Mut r, MVar] Int
run-test = do
  let root-pem = string-to-bytes __ED_ROOT__
  let chain-pem = string-to-bytes __ED_CHAIN__
  let key-pem = string-to-bytes __ED_KEY__
  case cert-pool-append-pem cert-pool-new root-pem of
    (roots, _) -> case tls-load-x509-key-pair chain-pem key-pem of
      Err _ -> 10
      Ok cert -> do
        let srv-cfg = tls-config-with-alpn ["http/1.1"] (tls-config-with-certificate cert tls-config-default)
        let cli-tls = tls-config-with-now __VALID_NOW__ (tls-config-with-roots roots tls-config-default)

        -- =================================================================
        -- Check 1: Default SsrfPolicy blocks IPv4, IPv6, IPv4-mapped IPv6,
        --          localhost, and multi-record DNS with any blocked IP!
        -- =================================================================
        hc-def-res <- http-client-new (http-client-config-default ())
        case hc-def-res of
          Err _ -> 11
          Ok hc-def -> do
            r1 <- http-client-fetch-url hc-def (Some cli-tls) "GET" "https://169.254.169.254/latest/meta-data/" Nil None
            r2 <- http-client-fetch-url hc-def (Some cli-tls) "GET" "https://127.0.0.1:443/" Nil None
            r3 <- http-client-fetch-url hc-def (Some cli-tls) "GET" "https://localhost:443/" Nil None
            r4 <- http-client-fetch-url hc-def (Some cli-tls) "GET" "https://[::1]:443/" Nil None
            r5 <- http-client-fetch-url hc-def (Some cli-tls) "GET" "https://[fe80::1]:443/" Nil None
            r6 <- http-client-fetch-url hc-def (Some cli-tls) "GET" "https://[fc00::1]:443/" Nil None
            r7 <- http-client-fetch-url hc-def (Some cli-tls) "GET" "https://[::ffff:169.254.169.254]:443/" Nil None
            let b1 = is-err-code r1 client-err-ssrf-blocked
            let b2 = is-err-code r2 client-err-ssrf-blocked
            let b3 = is-err-code r3 client-err-ssrf-blocked
            let b4 = is-err-code r4 client-err-ssrf-blocked
            let b5 = is-err-code r5 client-err-ssrf-blocked
            let b6 = is-err-code r6 client-err-ssrf-blocked
            let b7 = is-err-code r7 client-err-ssrf-blocked
            let sp-def = ssrf-policy-default ()
            -- Multi-record DNS: public first, blocked second (IPv4 or IPv6 or IPv4-mapped IPv6) MUST STILL BLOCK!
            let d1 = is-ip-err (http-client-parse-resolved-addrs sp-def (string-to-bytes "93.184.216.34:443\n169.254.169.254:443\n")) client-err-ssrf-blocked
            let d2 = is-ip-err (http-client-parse-resolved-addrs sp-def (string-to-bytes "93.184.216.34:443\n[::1]:443\n")) client-err-ssrf-blocked
            let d3 = is-ip-err (http-client-parse-resolved-addrs sp-def (string-to-bytes "93.184.216.34:443\n[fe80::1]:443\n")) client-err-ssrf-blocked
            let d4 = is-ip-err (http-client-parse-resolved-addrs sp-def (string-to-bytes "93.184.216.34:443\n[::ffff:127.0.0.1]:443\n")) client-err-ssrf-blocked
            -- Clean dual-stack public DNS succeeds (IPv4 preferred when both public; IPv6 when IPv6-only)
            let d5 = (case http-client-parse-resolved-addrs sp-def (string-to-bytes "93.184.216.34:443\n[2606:2800:220:1:248:1893:25c8:1946]:443\n") of
              Ok ip -> not (client-ip-is-v6 ip) && eq-u32 ip.cip-v4 (ssrf-ipv4-from-octets 93 184 216 34)
              Err _ -> False)
            let d6 = (case http-client-parse-resolved-addrs sp-def (string-to-bytes "[2606:2800:220:1:248:1893:25c8:1946]:443\n") of
              Ok ip -> client-ip-is-v6 ip && ne-u64 ip.cip-v6-hi 0
              Err _ -> False)
            _ <- http-client-destroy hc-def
            if not (b1 && b2 && b3 && b4 && b5 && b6 && b7) then 20
              else if not (d1 && d2 && d3 && d4 && d5 && d6) then 21
              else do
                -- =============================================================
                -- Checks 2, 3, 4: Live Loopback HTTPS Security Tests
                -- =============================================================
                la <- darwin-tcp-listen-reuseport 0 16
                case la of
                  Err _ -> 12
                  Ok (lfd-a, port-a) -> do
                    lb <- darwin-tcp-listen-reuseport 0 16
                    case lb of
                      Err _ -> do
                        _ <- darwin-close-fd lfd-a
                        13
                      Ok (lfd-b, port-b) -> do
                        lp <- darwin-tcp-listen-reuseport 0 16
                        case lp of
                          Err _ -> do
                            _ <- darwin-close-fd lfd-a
                            _ <- darwin-close-fd lfd-b
                            14
                          Ok (lfd-plain, port-plain) -> do
                            let ccfg = http-client-config-with-alpn-h2 False
                                         (http-client-config-with-ssrf (ssrf-policy-allow-loopback ())
                                           (http-client-config-default ()))
                            hc-res <- http-client-new ccfg
                            case hc-res of
                              Err _ -> do
                                _ <- darwin-close-fd lfd-a
                                _ <- darwin-close-fd lfd-b
                                _ <- darwin-close-fd lfd-plain
                                15
                              Ok hc -> do
                                buf-a1 <- engine-dma-alloc 65536 4096
                                buf-a2 <- engine-dma-alloc 65536 4096
                                buf-b1 <- engine-dma-alloc 65536 4096
                                v-a1 <- var-new SlotIdle
                                v-a2 <- var-new SlotIdle
                                v-b1 <- var-new SlotIdle
                                v-acc-a <- var-new (0: U32)
                                v-acc-b <- var-new (0: U32)
                                v-plain-hit <- var-new False
                                v-b-leaked <- var-new False
                                v-b-had-safe <- var-new False

                                let loc-down = string-concat "http://127.0.0.1:" (string-concat (string-from-u64 (u16-to-u64 port-plain)) "/plain")
                                let loc-cross = string-concat "https://127.0.0.1:" (string-concat (string-from-u64 (u16-to-u64 port-b)) "/secret")
                                let resp-a = (\sni raw-req ->
                                  if bytes-contains-str raw-req "/downgrade" then
                                    string-concat "HTTP/1.1 302 Found\r\nLocation: " (string-concat loc-down "\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                                  else if bytes-contains-str raw-req "/cross" then
                                    string-concat "HTTP/1.1 302 Found\r\nLocation: " (string-concat loc-cross "\r\nContent-Length: 0\r\nConnection: keep-alive\r\n\r\n")
                                  else
                                    let slen = string-from-u64 (wrapping-i64-to-u64 (string-byte-length-i64 sni)) in
                                    string-concat "HTTP/1.1 200 OK\r\nContent-Length: " (string-concat slen (string-concat "\r\nConnection: keep-alive\r\n\r\n" sni)))
                                let resp-b = (\_ raw-req -> do
                                  let leaked = bytes-contains-str raw-req "top-secret"
                                                 | bytes-contains-str raw-req "Authorization"
                                                 | bytes-contains-str raw-req "authorization"
                                                 | bytes-contains-str raw-req "sid=abc"
                                                 | bytes-contains-str raw-req "Cookie"
                                  _ <- var-write v-b-leaked leaked
                                  _ <- var-write v-b-had-safe (bytes-contains-str raw-req "keep-me")
                                  "HTTP/1.1 200 OK\r\nContent-Length: 9\r\nConnection: keep-alive\r\n\r\ncross-ok!")

                                let tick-all = (\_ -> do
                                  acc-p <- darwin-tcp-accept-nonblock lfd-plain
                                  _ <- (case acc-p of
                                    Ok pfd -> do
                                      _ <- var-write v-plain-hit True
                                      _ <- darwin-close-fd pfd
                                      ()
                                    Err _ -> ())
                                  _ <- tick-slot lfd-a srv-cfg (wrapping-u64-to-i64 buf-a1) v-a1 v-acc-a resp-a
                                  _ <- tick-slot lfd-a srv-cfg (wrapping-u64-to-i64 buf-a2) v-a2 v-acc-a resp-a
                                  tick-slot lfd-b srv-cfg (wrapping-u64-to-i64 buf-b1) v-b1 v-acc-b resp-b)

                                let base-a = string-concat "https://127.0.0.1:" (string-from-u64 (u16-to-u64 port-a))

                                -- Check 2: `https:// -> http://` downgrade blocked!
                                r-down <- http-client-fetch-url-coop hc (Some cli-tls) "GET" (string-concat base-a "/downgrade") Nil None tick-all True
                                plain-hit <- var-read v-plain-hit
                                let ok-down = is-err-code r-down client-err-redirect-downgrade && not plain-hit

                                -- Check 3: Cross-origin HTTPS redirect strips Authorization & Cookie, keeps X-Safe!
                                let hdrs-cross = [("Authorization", "Bearer top-secret"), ("Cookie", "sid=abc"), ("X-Safe", "keep-me")]
                                r-cross <- http-client-fetch-url-coop hc (Some cli-tls) "GET" (string-concat base-a "/cross") hdrs-cross None tick-all True
                                b-leaked <- var-read v-b-leaked
                                b-safe <- var-read v-b-had-safe
                                let ok-cross = (case r-cross of
                                  Err _ -> False
                                  Ok resp ->
                                    eq-u16 resp.cresp-status 200
                                      && eq-u8 resp.cresp-redirects 1
                                      && not resp.cresp-auth-sent
                                      && str-eq (bytes-to-str resp.cresp-body) "cross-ok!"
                                      && not b-leaked
                                      && b-safe)

                                -- Release Check 2/3 client pool so both lfd-a server slots are free for Check 4
                                _ <- http-client-destroy hc
                                _ <- tick-all ()
                                _ <- tick-all ()

                                -- Check 4: SNI / origin mismatch NEVER reuses another host's pooled TLS connection!
                                -- Use a fresh HttpClient to count exact SNI handshakes & pool hits.
                                ok-sni <- (do
                                  sni-res <- http-client-new ccfg
                                  case sni-res of
                                    Err _ -> False
                                    Ok hc-sni -> do
                                      let tls-sni1 = tls-config-with-server-name "ed25519.test" cli-tls
                                      let tls-sni2 = tls-config-with-server-name "localhost" cli-tls
                                      let id-url = string-concat base-a "/id"
                                      q1 <- http-client-fetch-url-coop hc-sni (Some tls-sni1) "GET" id-url Nil None tick-all True
                                      q2 <- http-client-fetch-url-coop hc-sni (Some tls-sni2) "GET" id-url Nil None tick-all True
                                      q3 <- http-client-fetch-url-coop hc-sni (Some tls-sni1) "GET" id-url Nil None tick-all True
                                      q4 <- http-client-fetch-url-coop hc-sni (Some tls-sni2) "GET" id-url Nil None tick-all True
                                      st-sni <- http-client-tls-stats hc-sni
                                      _ <- http-client-destroy hc-sni
                                      let ok1 = (case q1 of Ok r -> not r.cresp-reused-conn && str-eq (bytes-to-str r.cresp-body) "ed25519.test"; Err _ -> False)
                                      let ok2 = (case q2 of Ok r -> not r.cresp-reused-conn && str-eq (bytes-to-str r.cresp-body) "localhost"; Err _ -> False)
                                      let ok3 = (case q3 of Ok r -> r.cresp-reused-conn && str-eq (bytes-to-str r.cresp-body) "ed25519.test"; Err _ -> False)
                                      let ok4 = (case q4 of Ok r -> r.cresp-reused-conn && str-eq (bytes-to-str r.cresp-body) "localhost"; Err _ -> False)
                                      ok1 && ok2 && ok3 && ok4
                                        && eq-u64 st-sni.ctls-stat-handshakes 2
                                        && eq-u64 st-sni.ctls-stat-pool-hits 2)

                                _ <- cleanup-slot v-a1
                                _ <- cleanup-slot v-a2
                                _ <- cleanup-slot v-b1
                                _ <- engine-dma-free buf-a1 65536
                                _ <- engine-dma-free buf-a2 65536
                                _ <- engine-dma-free buf-b1 65536
                                _ <- darwin-close-fd lfd-a
                                _ <- darwin-close-fd lfd-b
                                _ <- darwin-close-fd lfd-plain

                                if not ok-down then 22
                                  else if not ok-cross then 23
                                  else if not ok-sni then 24
                                  else 0

main: [IO r, IO, Mut r, MVar] Int
main = run-test
"#,
    );
    build_and_run_leak_checked("https-security-ssrf-sni", &src, 0);
}

// =========================================================================
// Test 4: Default Safe-Subset TLS 1.2 Fallback (`[Tls13, Tls12]`) +
//         `Net.Tls.Fast` TLS 1.2 Hardware Record Offload + `[Tls13]` Override
//   - TLS 1.2-only loopback HTTPS server (`tls-config-with-versions [Tls12]`)
//   - Default `HttpClient` (`[Tls13, Tls12]`) automatically falls back to
//     TLS 1.2, completes 5 keep-alive HTTPS requests over `Net.Tls.Fast`
//     TLS 1.2 AES-GCM (8B explicit nonce) with 1 handshake / 4 pool hits,
//     plus verifies ChaCha20-Poly1305 (0B explicit nonce) and
//     `http-client-tls-version ctls == Tls12`!
//   - Then configures `http-client-config-with-tls-versions cfg [Tls13]` AND
//     `tls-config-disable-version Tls12` and verifies connecting to the
//     TLS 1.2-only server is cleanly rejected (`client-err-tls-handshake`).
// =========================================================================

#[test]
fn https_ipv6_resolver_literals_and_complete_endpoint_validation() {
    let src = r#"
import data/bool
import data/bytes
import data/list
import data/machine
import data/result
import data/string
import net/http/client
import net/http/client/policy

rejected: String -> Bool
rejected raw = case http-client-parse-resolved-addrs (ssrf-policy-default ()) (string-to-bytes raw) of
  Err code -> eq-u8 code client-err-ssrf-blocked
  Ok _ -> False

accepted-v6: String -> U64 -> U64 -> Bool
accepted-v6 raw hi lo = case http-client-parse-resolved-addrs (ssrf-policy-default ()) (string-to-bytes raw) of
  Ok ip -> client-ip-is-v6 ip && eq-u64 ip.cip-v6-hi hi && eq-u64 ip.cip-v6-lo lo
  Err _ -> False

all: List Bool -> Bool
all values = case values of
  Nil -> True
  Cons first rest -> first && all rest

main: Int
main =
  let valid = all [
        accepted-v6 "2001:4860::abcd:1234\n" 0x2001486000000000 0xABCD1234,
        accepted-v6 "[2001:4860::abcd:1234]:443\r\n" 0x2001486000000000 0xABCD1234,
        accepted-v6 "[2001:4860::abcd:1234]:65535\n" 0x2001486000000000 0xABCD1234,
        accepted-v6 "[2001:4860::abcd:1234]\n" 0x2001486000000000 0xABCD1234,
        accepted-v6 "::ffff:93.184.216.34\n" 0 0x0000FFFF5DB8D822] in
  let refused = all [
        rejected "::ffff:127.0.0.1\n", rejected "::ffff:169.254.169.254\n",
        rejected "[::1]:443\n", rejected "[fe80::1]:443\n",
        rejected "[2001:4860::1]junk\n", rejected "[2001:4860::1]:\n",
        rejected "[2001:4860::1]:65536\n", rejected "[2001:4860::1]:443extra\n",
        rejected "[2001:4860::1]:-1\n", rejected "[2001:4860::1\n",
        rejected "2001::4860::1\n", rejected "2001:4860::xyz\n",
        rejected "93.184.216.34:65536\n", rejected "93.184.216.34:https\n",
        rejected "93.184.216.34:443\n::ffff:127.0.0.1\n"] in
  if valid && refused then 0 else 1
"#;
    build_and_run_leak_checked("ipv6-resolver-boundaries", src, 0);
}

#[test]
fn https_client_default_tls12_fallback_and_tls13_only_override() {
    let src = inject_ecdsa(
        r#"
import crypto/tls
import crypto/x509
import data/bool
import data/bytes
import data/list
import data/machine
import data/mutable/var
import data/nat
import data/option
import data/result
import data/string
import engine/reactor/darwin
import engine/types
import net/http/client
import net/http/client/policy
import net/tls/fast
import prim/atomic

data Tls12SrvConn
  | Srv12Idle: Tls12SrvConn
  | Srv12Hs: Fd -> TlsFastHandshake -> Tls12SrvConn
  | Srv12Est: Fd -> TlsFastConn -> U32 -> U32 -> Tls12SrvConn

make-entropy: U8 -> Bytes
make-entropy seed =
  let b = bytes-new 64 in
  let _ = fill-ent b 0 64 seed in
  b

fill-ent: Bytes -> Nat -> Nat -> U8 -> Unit
fill-ent b i n seed =
  if i >= n then ()
  else if i < bytes-len b then
    let _ = bytes-set-u8 b i (wrapping-add-u8 (wrapping-i64-to-u8 (nat-to-i64 i)) seed) in
    fill-ent b (i + 1) n seed
  else ()

copy-bytes-to-dma: Bytes -> Nat -> I64 -> Nat -> [MVar] Unit
copy-bytes-to-dma src i dst n =
  if i >= n then ()
  else if i < bytes-len src then do
    _ <- raw-store-u8 (wrapping-add-i64 dst (nat-to-i64 i)) (bytes-get-u8 src i)
    copy-bytes-to-dma src (i + 1) dst n
  else ()

copy-str-to-dma: String -> I64 -> [MVar] U32
copy-str-to-dma s dst = do
  let b = string-to-bytes s
  let n = bytes-len b
  _ <- copy-bytes-to-dma b 0 dst n
  wrapping-i64-to-u32 (bytes-len-i64 b)

dma-to-bytes: I64 -> U32 -> [MVar] Bytes
dma-to-bytes src len = do
  let n = u32-to-nat len
  let b = bytes-new n
  _ <- copy-dma-loop src b 0 n
  b

copy-dma-loop: I64 -> Bytes -> Nat -> Nat -> [MVar] Unit
copy-dma-loop src dst i n =
  if i >= n then ()
  else if i < bytes-len dst then do
    v <- raw-load-u8 (wrapping-add-i64 src (nat-to-i64 i))
    let _ = bytes-set-u8 dst i v
    copy-dma-loop src dst (i + 1) n
  else ()

copy-dma-raw: I64 -> I64 -> U32 -> [MVar] Unit
copy-dma-raw dst src n =
  if eq-u32 n 0 then ()
  else do
    v <- raw-load-u8 src
    _ <- raw-store-u8 dst v
    copy-dma-raw (wrapping-add-i64 dst 1) (wrapping-add-i64 src 1) (wrapping-sub-u32 n 1)

shift-left: I64 -> U32 -> U32 -> U32 -> [MVar] Unit
shift-left buf i skip rem =
  if ge-u32 i rem then ()
  else do
    v <- raw-load-u8 (wrapping-add-i64 buf (u32-to-i64 (wrapping-add-u32 skip i)))
    _ <- raw-store-u8 (wrapping-add-i64 buf (u32-to-i64 i)) v
    shift-left buf (wrapping-add-u32 i 1) skip rem

find-hdr-end: I64 -> U32 -> U32 -> [MVar] U32
find-hdr-end buf i len =
  if ge-u32 (wrapping-add-u32 i 3) len then 0
  else do
    b0 <- raw-load-u8 (wrapping-add-i64 buf (u32-to-i64 i))
    b1 <- raw-load-u8 (wrapping-add-i64 buf (u32-to-i64 (wrapping-add-u32 i 1)))
    b2 <- raw-load-u8 (wrapping-add-i64 buf (u32-to-i64 (wrapping-add-u32 i 2)))
    b3 <- raw-load-u8 (wrapping-add-i64 buf (u32-to-i64 (wrapping-add-u32 i 3)))
    if eq-u8 b0 13 && eq-u8 b1 10 && eq-u8 b2 13 && eq-u8 b3 10 then
      wrapping-add-u32 i 4
      else find-hdr-end buf (wrapping-add-u32 i 1) len

send-all-nb: Fd -> I64 -> U32 -> U32 -> [IO, MVar] Unit
send-all-nb fd addr off len =
  if ge-u32 off len then ()
  else do
    nw <- darwin-send-dma fd (wrapping-add-i64 addr (u32-to-i64 off)) (wrapping-sub-u32 len off)
    if gt-i32 nw 0 then send-all-nb fd addr (wrapping-add-u32 off (wrapping-i32-to-u32 nw)) len
      else ()

send-fatal-alert: Fd -> I64 -> TlsAlert -> [IO, MVar] Unit
send-fatal-alert fd scratch alert = do
  let alert-code = tls-alert-code alert
  case alert-code <= 255 of
    True -> do
      let code = wrapping-i64-to-u8 (nat-to-i64 alert-code)
      _ <- raw-store-u8 scratch 21
      _ <- raw-store-u8 (wrapping-add-i64 scratch 1) 3
      _ <- raw-store-u8 (wrapping-add-i64 scratch 2) 3
      _ <- raw-store-u8 (wrapping-add-i64 scratch 3) 0
      _ <- raw-store-u8 (wrapping-add-i64 scratch 4) 2
      _ <- raw-store-u8 (wrapping-add-i64 scratch 5) 2
      _ <- raw-store-u8 (wrapping-add-i64 scratch 6) code
      send-all-nb fd scratch 0 7
    False -> ()

data Srv12DecRes = {
  sdr12-wlen: U32,
  sdr12-plen: U32,
  sdr12-closed: Bool,
  sdr12-pad: U32,

}
srv12-decrypt-loop: TlsFastConn -> I64 -> I64 -> U32 -> U32 -> [MVar] Srv12DecRes
srv12-decrypt-loop fast rx-wire rx-plain wlen plen =
  if lt-u32 wlen 5 then Srv12DecRes wlen plen False 0
  else do
    b3 <- raw-load-u8 (wrapping-add-i64 rx-wire 3)
    b4 <- raw-load-u8 (wrapping-add-i64 rx-wire 4)
    let rlen = bit-or-u32 (wrapping-shl-u32 (u8-to-u32 b3) 8) (u8-to-u32 b4)
    let tot = wrapping-add-u32 rlen 5
    case lt-u32 wlen tot of
      True -> Srv12DecRes wlen plen False 0
      False -> do
        rec <- tls-fast-conn-open-in-place-tls12 fast rx-wire tot
        let rem = wrapping-sub-u32 wlen tot
        if not (tls-fast-record-ok rec) then Srv12DecRes 0 plen True 0
          else if eq-u8 rec.rec-inner-type 21 then Srv12DecRes 0 plen True 0
          else do
            let pay-len = if eq-u8 rec.rec-inner-type 23 then rec.rec-payload-len else 0
            _ <- copy-dma-raw (wrapping-add-i64 rx-plain (u32-to-i64 plen)) rec.rec-addr pay-len
            _ <- if gt-u32 rem 0 then shift-left rx-wire 0 tot rem else ()
            srv12-decrypt-loop fast rx-wire rx-plain rem (wrapping-add-u32 plen pay-len)

srv12-tick: forall r.
     Fd -> TlsConfig -> I64 -> String
  -> Var r Tls12SrvConn -> Var r U32 -> Var r U32 -> Var r U8
  -> [IO, Mut r, MVar] Unit
srv12-tick lfd srv-cfg buf resp-str v-conn v-acc v-reqs v-ver = do
  let rx-wire = buf
  let rx-plain = wrapping-add-i64 buf 20480
  let tx-wire = wrapping-add-i64 buf 40960
  st <- var-read v-conn
  case st of
    Srv12Idle -> do
      acc-res <- darwin-tcp-accept-nonblock lfd
      case acc-res of
        Err _ -> ()
        Ok cfd -> do
          prev-acc <- var-read v-acc
          let nacc = wrapping-add-u32 prev-acc 1
          _ <- var-write v-acc nacc
          case tls-fast-server-new srv-cfg (make-entropy (wrapping-add-u8 71 (wrapping-u32-to-u8 nacc))) of
            Err _ -> do
              _ <- darwin-close-fd cfd
              ()
            Ok hs ->
              var-write v-conn (Srv12Hs cfd hs)
    Srv12Hs cfd hs -> do
      nr <- darwin-recv-dma cfd rx-wire 16384
      case gt-i32 nr 0 of
        True -> do
          chunk <- dma-to-bytes rx-wire (wrapping-i32-to-u32 nr)
          case tls-fast-server-feed hs chunk of
            Err e -> do
              _ <- send-fatal-alert cfd tx-wire (tls-error-alert e)
              _ <- darwin-close-fd cfd
              var-write v-conn Srv12Idle
            Ok (hs2, wire-out, app-out, _) -> do
              let wlen = wrapping-i64-to-u32 (bytes-len-i64 wire-out)
              _ <- if gt-u32 wlen 0 then send-all-nb cfd (bytes-data wire-out) 0 wlen else ()
              let _kw = bytes-len wire-out
              case tls-fast-server-handshake-complete hs2 of
                True -> do
                  fast <- tls-fast-server-handoff hs2
                  case tls-fast-conn-is-valid fast of
                    True -> do
                      ver <- tls-fast-conn-tls-version fast
                      _ <- var-write v-ver ver
                      let alen = wrapping-i64-to-u32 (bytes-len-i64 app-out)
                      _ <- if gt-u32 alen 0 then copy-bytes-to-dma app-out 0 rx-plain (u32-to-nat alen) else ()
                      var-write v-conn (Srv12Est cfd fast 0 alen)
                    False -> do
                      _ <- darwin-close-fd cfd
                      var-write v-conn Srv12Idle
                False ->
                  var-write v-conn (Srv12Hs cfd hs2)
        False ->
          if eq-i32 nr 0 then do
            _ <- darwin-close-fd cfd
            var-write v-conn Srv12Idle
          else ()
    Srv12Est cfd fast wlen0 plen0 -> do
      nr <- darwin-recv-dma cfd (wrapping-add-i64 rx-wire (u32-to-i64 wlen0)) (saturating-sub-u32 20480 wlen0)
      case eq-i32 nr 0 of
        True -> do
          _ <- tls-fast-conn-destroy fast
          _ <- darwin-close-fd cfd
          var-write v-conn Srv12Idle
        False -> do
          let wlen1 = if gt-i32 nr 0 then wrapping-add-u32 wlen0 (wrapping-i32-to-u32 nr) else wlen0
          dres <- srv12-decrypt-loop fast rx-wire rx-plain wlen1 plen0
          let wlen2 = dres.sdr12-wlen
          let plen2 = dres.sdr12-plen
          case dres.sdr12-closed of
            True -> do
              _ <- tls-fast-conn-destroy fast
              _ <- darwin-close-fd cfd
              var-write v-conn Srv12Idle
            False -> do
              hend <- find-hdr-end rx-plain 0 plen2
              case gt-u32 hend 0 of
                True -> do
                  prev-reqs <- var-read v-reqs
                  _ <- var-write v-reqs (wrapping-add-u32 prev-reqs 1)
                  let hdr-off = tls-fast-tls12-header-len (tls-fast-conn-tx-key fast)
                  rlen <- copy-str-to-dma resp-str (wrapping-add-i64 tx-wire (u32-to-i64 hdr-off))
                  tw <- tls-fast-conn-seal-in-place-tls12 fast tx-wire rlen 23
                  _ <- if gt-u32 tw 0 then send-all-nb cfd tx-wire 0 tw else ()
                  let rem = saturating-sub-u32 plen2 hend
                  _ <- if gt-u32 rem 0 then shift-left rx-plain 0 hend rem else ()
                  var-write v-conn (Srv12Est cfd fast wlen2 rem)
                False ->
                  var-write v-conn (Srv12Est cfd fast wlen2 plen2)

cleanup-srv12: forall r. Var r Tls12SrvConn -> [IO, Mut r, MVar] Unit
cleanup-srv12 v = do
  st <- var-read v
  case st of
    Srv12Idle -> ()
    Srv12Hs fd _ -> do
      _ <- darwin-close-fd fd
      var-write v Srv12Idle
    Srv12Est fd fast _ _ -> do
      _ <- tls-fast-conn-destroy fast
      _ <- darwin-close-fd fd
      var-write v Srv12Idle

bytes-to-str: Bytes -> String
bytes-to-str b = case string-from-bytes b of
  Some s -> s
  None -> ""

str-eq: String -> String -> Bool
str-eq a b = eq-i64 (string-compare a b) 0

ver-list-eq: List TlsVersion -> List TlsVersion -> Bool
ver-list-eq xs ys = case (xs, ys) of
  (Nil, Nil) -> True
  (Cons a tail-a, Cons b tail-b) -> tls-version-equal a b && ver-list-eq tail-a tail-b
  _ -> False

is-err-code: Result U8 ClientResponse -> U8 -> Bool
is-err-code r want = case r of
  Err e -> eq-u8 e want
  Ok _ -> False

run-tls12-loop: forall r. HttpClient -> TlsConfig -> String -> String -> ( [IO, Mut r, MVar] Unit) -> U32 -> U32
  -> [IO r, IO, Mut r, MVar] Bool
run-tls12-loop hc cli-tls url want-body tick i n =
  if ge-u32 i n then True
  else do
    res <- http-client-fetch-url-coop hc (Some cli-tls) "GET" url Nil None tick True
    case res of
      Err _ -> False
      Ok resp -> do
        let expect-reused = gt-u32 i 0
        if ne-u16 resp.cresp-status 200 then False
          else if resp.cresp-reused-conn /= expect-reused then False
          else if not (str-eq (bytes-to-str resp.cresp-body) want-body) then False
          else run-tls12-loop hc cli-tls url want-body tick (wrapping-add-u32 i 1) n

run-test: forall r. [IO r, IO, Mut r, MVar] Int
run-test = do
  let cfg-def = http-client-config-default ()
  let cfg-v13 = http-client-config-with-tls-versions cfg-def [Tls13]
  let cfg-ok = (
    ver-list-eq (http-client-config-tls-versions cfg-def) [Tls13, Tls12]
      && ver-list-eq (http-client-config-tls-versions cfg-v13) [Tls13])
  case not cfg-ok of
    True -> 9
    False -> do
      let root-pem = string-to-bytes __EC_ROOT__
      let chain-pem = string-to-bytes __EC_CHAIN__
      let key-pem = string-to-bytes __EC_KEY__
      case cert-pool-append-pem cert-pool-new root-pem of
        (roots, _) -> case tls-load-x509-key-pair chain-pem key-pem of
          Err _ -> 10
          Ok cert -> do
            -- TLS 1.2-only server (AES-GCM default + ChaCha20-Poly1305 second listener)
            let srv-cfg-gcm = (
              tls-config-with-cipher-suites [TlsEcdheEcdsaWithAes128GcmSha256]
                (tls-config-with-alpn ["http/1.1"]
                  (tls-config-with-versions [Tls12]
                    (tls-config-with-certificate cert tls-config-server-default))))
            let srv-cfg-chacha = (
              tls-config-with-cipher-suites [TlsEcdheEcdsaWithChacha20Poly1305Sha256] srv-cfg-gcm)
            -- Client TLS config based on `tls-config-client-default` (`[Tls13, Tls12]`)
            let cli-tls = tls-config-with-now __VALID_NOW__ (tls-config-with-roots roots tls-config-client-default)
            let cli-tls-no12 = tls-config-disable-version Tls12 cli-tls
            l1 <- darwin-tcp-listen-reuseport 0 16
            case l1 of
              Err _ -> 11
              Ok (lfd1, port1) -> do
                l2 <- darwin-tcp-listen-reuseport 0 16
                case l2 of
                  Err _ -> do
                    _ <- darwin-close-fd lfd1
                    12
                  Ok (lfd2, port2) -> do
                    let base-ccfg = (
                      http-client-config-with-alpn-h2 False
                        (http-client-config-with-ssrf (ssrf-policy-allow-loopback ())
                          (http-client-config-default ())))
                    let strict-ccfg = http-client-config-with-tls-versions base-ccfg [Tls13]
                    hc-res <- http-client-new base-ccfg
                    case hc-res of
                      Err _ -> do
                        _ <- darwin-close-fd lfd1
                        _ <- darwin-close-fd lfd2
                        13
                      Ok hc -> do
                        sbuf1 <- engine-dma-alloc 65536 4096
                        sbuf2 <- engine-dma-alloc 65536 4096
                        v-conn1 <- var-new Srv12Idle
                        v-acc1 <- var-new (0: U32)
                        v-reqs1 <- var-new (0: U32)
                        v-ver1 <- var-new (0: U8)
                        v-conn2 <- var-new Srv12Idle
                        v-acc2 <- var-new (0: U32)
                        v-reqs2 <- var-new (0: U32)
                        v-ver2 <- var-new (0: U8)
                        let resp1 = "HTTP/1.1 200 OK\r\nContent-Length: 14\r\nConnection: keep-alive\r\n\r\ntls12-gcm-fast"
                        let resp2 = "HTTP/1.1 200 OK\r\nContent-Length: 17\r\nConnection: keep-alive\r\n\r\ntls12-chacha-fast"
                        let tick1 = (\_ -> srv12-tick lfd1 srv-cfg-gcm (wrapping-u64-to-i64 sbuf1) resp1 v-conn1 v-acc1 v-reqs1 v-ver1)
                        let tick2 = (\_ -> srv12-tick lfd2 srv-cfg-chacha (wrapping-u64-to-i64 sbuf2) resp2 v-conn2 v-acc2 v-reqs2 v-ver2)
                        let url1 = string-concat "https://127.0.0.1:" (string-concat (string-from-u64 (u16-to-u64 port1)) "/tls12")
                        let url2 = string-concat "https://127.0.0.1:" (string-concat (string-from-u64 (u16-to-u64 port2)) "/chacha")

                        -- 1. 5 keep-alive HTTPS requests over TLS 1.2 AES-GCM (8B explicit nonce)
                        ok5 <- run-tls12-loop hc cli-tls url1 "tls12-gcm-fast" tick1 0 5
                        tst1 <- http-client-tls-stats hc
                        cst1 <- http-client-stats hc
                        acc1 <- var-read v-acc1
                        reqs1 <- var-read v-reqs1
                        srv-ver1 <- var-read v-ver1
                        -- A changed cipher policy must not reuse the idle AES-128 connection.
                        reject-aes128 <- http-client-fetch-url-coop hc (Some (tls-config-disable-aes128 cli-tls)) "GET" url1 Nil None tick1 True
                        let ok-rej-aes128 = is-err-code reject-aes128 client-err-tls-handshake
                        reject-tls12 <- http-client-fetch-url-coop hc (Some (tls-config-disable-version Tls12 cli-tls)) "GET" url1 Nil None tick1 True
                        let ok-rej-pooled-tls12 = is-err-code reject-tls12 client-err-tls-handshake
                        reject-empty <- http-client-fetch-url-coop hc (Some (tls-config-with-versions Nil cli-tls)) "GET" url1 Nil None tick1 True
                        let ok-rej-empty = is-err-code reject-empty client-err-tls-handshake

                        -- 2. 2 keep-alive HTTPS requests over TLS 1.2 ChaCha20-Poly1305 (0B explicit nonce)
                        ok-cc <- run-tls12-loop hc cli-tls url2 "tls12-chacha-fast" tick2 0 2
                        srv-ver2 <- var-read v-ver2
                        reject-chacha <- http-client-fetch-url-coop hc (Some (tls-config-disable-chacha20 cli-tls)) "GET" url2 Nil None tick2 True
                        let ok-rej-chacha = is-err-code reject-chacha client-err-tls-handshake

                        -- 3. Direct `http-client-tls-connect-coop` verifies `http-client-tls-version ctls == Tls12`
                        _ <- http-client-destroy hc
                        _ <- tick1 ()
                        _ <- tick1 ()
                        ok-direct <- (do
                          d-res <- http-client-new base-ccfg
                          case d-res of
                            Err _ -> False
                            Ok hc-d -> do
                              res <- (do
                                c-res <- http-client-tls-connect-coop hc-d (Some cli-tls) ipv4-loopback port1 "127.0.0.1" tick1 True
                                case c-res of
                                  Err _ -> False
                                  Ok ctls -> do
                                    let vok = tls-version-equal (http-client-tls-version ctls) Tls12
                                    _ <- http-client-tls-close ctls
                                    vok)
                              _ <- http-client-destroy hc-d
                              res)
                        _ <- tick1 ()
                        _ <- tick1 ()

                        -- 4. `http-client-config-with-tls-versions cfg [Tls13]` rejects TLS 1.2-only server!
                        ok-rej-cfg <- (do
                          s-res <- http-client-new strict-ccfg
                          case s-res of
                            Err _ -> False
                            Ok hc-strict -> do
                              r <- http-client-fetch-url-coop hc-strict (Some cli-tls) "GET" url1 Nil None tick1 True
                              _ <- http-client-destroy hc-strict
                              is-err-code r client-err-tls-handshake)
                        _ <- tick1 ()
                        _ <- tick1 ()

                        -- 5. `tls-config-disable-version Tls12` kill-switch rejects TLS 1.2-only server!
                        ok-rej-ks <- (do
                          k-res <- http-client-new base-ccfg
                          case k-res of
                            Err _ -> False
                            Ok hc-ks -> do
                              r <- http-client-fetch-url-coop hc-ks (Some cli-tls-no12) "GET" url1 Nil None tick1 True
                              _ <- http-client-destroy hc-ks
                              is-err-code r client-err-tls-handshake)

                        _ <- cleanup-srv12 v-conn1
                        _ <- cleanup-srv12 v-conn2
                        _ <- engine-dma-free sbuf1 65536
                        _ <- engine-dma-free sbuf2 65536
                        _ <- darwin-close-fd lfd1
                        _ <- darwin-close-fd lfd2

                        if not ok5 then 20
                          else if ne-u64 tst1.ctls-stat-handshakes 1 then 21
                          else if ne-u64 tst1.ctls-stat-pool-hits 4 then 22
                          else if ne-u64 cst1.cs-h1-requests 5 then 23
                          else if ne-u32 acc1 1 || ne-u32 reqs1 5 then 24
                          else if ne-u8 srv-ver1 1 then 25
                          else if not ok-cc || ne-u8 srv-ver2 1 then 26
                          else if not ok-direct then 27
                          else if not ok-rej-cfg then 28
                          else if not ok-rej-ks then 29
                          else if not ok-rej-aes128 then 30
                          else if not ok-rej-chacha then 31
                          else if not ok-rej-pooled-tls12 then 32
                          else if not ok-rej-empty then 33
                          else 0

main: [IO r, IO, Mut r, MVar] Int
main = run-test
"#,
    );
    build_and_run_leak_checked("https-tls12-fallback-and-tls13-override", &src, 0);
}
