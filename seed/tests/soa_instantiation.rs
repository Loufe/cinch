//! Integration tests for Option 1 on-demand polymorphic instantiation from
//! `.cpk` `native_module` tables and byte-level SoA `Storable` / `PackedCol`
//! + `Represent` abstractions.
//!
//! Routed through `common::build_executable` so the exact same suite runs
//! against both the Rust seed and the Stage 3 self-hosted compiler via
//! `tooling/run-stage-targets.sh --compiler ... soa_instantiation`.

mod common;

use std::path::PathBuf;
use std::process::Command;

fn make_project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cinch-soa-inst-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp project dir");
    for (fname, content) in files {
        std::fs::write(dir.join(fname), content).expect("write source file");
    }
    dir
}

fn build_and_run_leak_checked(name: &str, files: &[(&str, &str)]) -> i32 {
    let dir = make_project(name, files);
    let exe = common::build_executable(&dir, "Main.cinch", "app")
        .unwrap_or_else(|e| panic!("{name}: build failed:\n{e}"));
    let out = Command::new(&exe)
        .env("CINCH_RC_DEBUG", "1")
        .env("CINCH_LEAK_CHECK", "1")
        .output()
        .unwrap_or_else(|e| panic!("{name}: run failed: {e}"));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("leaked=0") || !stderr.contains("leaked="),
        "{name}: expected zero leaks, got stderr:\n{stderr}"
    );
    let _ = std::fs::remove_dir_all(&dir);
    out.status.code().unwrap_or(-1)
}

#[test]
fn on_demand_polymorphic_instantiation_unrooted_types() {
    let src = r#"
import data/bool (not)
import data/list (nub, list-length, intersperse)
import data/option (Option, Some, None)
import data/nat
import relation/eq (Eq, (==))

data Pair2 = { a: U64, b: U64 }

instance Eq_Pair2: Eq Pair2
  (==) x y = x.a == y.a && x.b == y.b
  (/=) x y = not (x == y)

data TwoTag
  | TA: U64 -> TwoTag
  | TB: U64 -> TwoTag

instance Eq_TwoTag: Eq TwoTag
  (==) x y = case (x, y) of
    (TA a, TA b) -> a == b
    (TB a, TB b) -> a == b
    _ -> False
  (/=) x y = not (x == y)

main: Int
main =
  let p1 = Pair2 1 2 in
  let p2 = Pair2 3 4 in
  let ok-pair = (Some p1) == (Some (Pair2 1 2)) && list-length (nub ([p1, p1, p2]: List Pair2)) == 2 in
  let ok-tag = (Some (TA 7)) == (Some (TA 7)) && list-length (nub (intersperse (TB 0) ([TA 1, TA 1, TA 2]: List TwoTag))) == 4 in
  let ok-opt = (Some (Some (9: U64))) == (Some (Some (9: U64))) && list-length (nub (intersperse (None: Option U64) ([Some 1, Some 1, Some 2]: List (Option U64)))) == 4 in
  if ok-pair && ok-tag && ok-opt then 0 else 1
"#;
    let code = build_and_run_leak_checked("unrooted-poly", &[("Main.cinch", src)]);
    assert_eq!(code, 0, "on-demand polymorphic instantiation program must exit 0");
}

#[test]
fn soa_storable_packed_col_cow_roundtrip() {
    let src = r#"
import data/bool
import data/bytes (bytes-new, bytes-len, bytes-copy-range, bytes-get-u8, bytes-set-u8, bytes-load-le32, bytes-store-le32)
import data/machine (eq-u8, eq-u32, eq-u64)
import data/option (Option, Some, None)
import relation/eq (Eq, (==))

foreign import ccall "cinch.runtime.bytesEnsureUnique" raw-bytes-ensure-unique: Bytes -> Bytes

#[repr(unboxed)]
data NodeId = { raw: U64 }

instance Eq_NodeId: Eq NodeId
  (==) a b = eq-u64 (a.raw) (b.raw)
  (/=) a b = not (eq-u64 (a.raw) (b.raw))

data Proxy a
  | Proxy: Proxy a

signature Storable a
  storable-size: Proxy a -> Nat
  storable-peek: Bytes -> Nat -> a
  storable-poke: Bytes -> Nat -> a -> Unit

instance Storable_U8: Storable U8
  storable-size _ = 1
  storable-peek buf off =
    if off < bytes-len buf then bytes-get-u8 buf off else 0
  storable-poke buf off v =
    if off < bytes-len buf then bytes-set-u8 buf off v else ()

instance Storable_U32: Storable U32
  storable-size _ = 4
  storable-peek buf off =
    if off + 4 <= bytes-len buf then bytes-load-le32 buf off else 0
  storable-poke buf off v =
    if off + 4 <= bytes-len buf then bytes-store-le32 buf off v else ()

data PackedCol a = {
  data-buf: Bytes,
  count: Nat,
}

pcol-empty: forall a. PackedCol a
pcol-empty = PackedCol (bytes-new 0) 0

pcol-push: forall a. (st: Storable a) => PackedCol a -> a -> PackedCol a
pcol-push col v =
  let
    sz = storable-size (Proxy: Proxy a)
    need = (col.count + 1) * sz
    src = col.data-buf
    cur = bytes-len src
    target = if cur == 0 then sz * 4 else cur * 2
    cap = if target < need then need else target
    grown = if need <= cur then raw-bytes-ensure-unique src
            else (
              let fresh = bytes-new cap in
              let _ = if 0 + cur <= bytes-len fresh && 0 + cur <= bytes-len src then
                        bytes-copy-range fresh src 0 0 cur
                      else () in
              fresh
            )
    _ = storable-poke grown (col.count * sz) v
  in PackedCol grown (col.count + 1)

pcol-get: forall a. (st: Storable a) => PackedCol a -> Nat -> Option a
pcol-get col idx =
  if idx < col.count then Some (storable-peek (col.data-buf) (idx * storable-size (Proxy: Proxy a)))
  else None

pcol-set: forall a. (st: Storable a) => PackedCol a -> Nat -> a -> PackedCol a
pcol-set col idx v =
  if idx < col.count then
    let
      u = raw-bytes-ensure-unique (col.data-buf)
      _ = storable-poke u (idx * storable-size (Proxy: Proxy a)) v
    in PackedCol u (col.count)
  else col

main: Int
main =
  let c0 = pcol-push (pcol-push (pcol-push (pcol-empty: PackedCol U32) 10) 20) 30 in
  let snap = c0 in
  let c1 = pcol-set c0 1 99 in
  let ok-snap = case pcol-get snap 1 of Some v -> eq-u32 v 20; None -> False in
  let ok-mut = case pcol-get c1 1 of Some v -> eq-u32 v 99; None -> False in
  let ok-end = case pcol-get c1 2 of Some v -> eq-u32 v 30; None -> False in
  let tags0 = pcol-push (pcol-push (pcol-empty: PackedCol U8) 7) 42 in
  let ok-tag = case pcol-get tags0 1 of Some b -> eq-u8 b 42; None -> False in
  if ok-snap && ok-mut && ok-end && ok-tag then 0 else 1
"#;
    let code = build_and_run_leak_checked("storable-cow", &[("Main.cinch", src)]);
    assert_eq!(code, 0, "SoA Storable/PackedCol COW test must exit 0");
}
