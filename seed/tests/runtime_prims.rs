//! Platform externs and published digest vectors through the standard library.

mod common;

use cinch::driver::Mode;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The intrinsics under test, as the prelude will declare them.
const PRIMS: &str = r#"

import data/bytes
import data/nat

export random-bytes, fs-mkdir, fs-remove, fs-temp-dir, signal-send

foreign import ccall "cinch.runtime.randomBytes" random-bytes: Nat -> Bytes
foreign import ccall "cinch.runtime.fsMkdir" fs-mkdir: Bytes -> Bool -> I64
foreign import ccall "cinch.runtime.fsRemove" fs-remove: Bytes -> Bool -> I64
foreign import ccall "cinch.runtime.fsTempDir" fs-temp-dir: Unit -> Bytes
foreign import ccall "cinch.runtime.signalSend" signal-send: I64 -> I64 -> I64
"#;

fn run_project(name: &str, main_src: &str) -> i32 {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir: PathBuf = std::env::temp_dir().join(format!(
        "cinch_prims_{}_{}_{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst),
        name
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp project dir");
    std::fs::write(dir.join("Prims.cinch"), PRIMS).expect("write Prims");
    std::fs::write(dir.join("Main.cinch"), main_src).expect("write Main");
    // The checker's elaboration recursion runs near the default
    // test-thread stack at the whole-prelude baseline, and the digest
    // checks carry deep list literals; compile on a thread with a
    // generous stack so the slice is not sensitive to the harness
    // default (as `tests/lib_base64.rs` does).
    match common::drive(Mode::Run, &dir, "Main.cinch", None) {
        Ok(code) => code,
        Err(e) => panic!("{name}: compilation failed: {e}"),
    }
}

fn expect_ok(name: &str, main_src: &str) {
    let code = run_project(name, main_src);
    assert_eq!(code, 0, "{name}: check bitmask {code}");
}

/// A fresh scratch directory for one probe.
fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cinch_prims_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

/// A path as a Cinch string literal.
fn lit(p: &Path) -> String {
    let mut out = String::from("\"");
    for ch in p.to_string_lossy().chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[test]
fn crypto_digests_match_published_vectors() {
    let source = std::fs::read_to_string("tests/cinch/runtime_prims/crypto_digests_match_published_vectors.cinch").unwrap();
    // Recycle intermediate blocks in the million-byte vectors. Keeping every
    // freed block in quarantine measures cumulative allocation, not peak use.
    let (code, output) = common::source_frontend::run_project_source_io(
        &source, &[], &[("CINCH_RC_DEBUG", "0")],
    ).unwrap();
    assert_eq!(code, 0, "{output}");
}

#[test]
fn random_bytes_have_the_requested_length_and_differ() {
    expect_ok(
        "random",
        r#"

import data/bytes
import Prims

-- Buffers of different lengths differ; a scan index within both
-- lengths proves both reads.
differs-at: (i <= bytes-len a) => (a: Bytes) -> (b: Bytes) -> (i: Nat) -> Bool
differs-at a b i = case i == bytes-len a of
  True -> False
  False -> if i < bytes-len b then (if bytes-get a i == bytes-get b i then differs-at a b (i + 1) else True) else True

main: Int
main =
  let r1 = random-bytes 16 in
  let r2 = random-bytes 16 in
  let c1 = if bytes-len r1 == 16 then 0 else 1 in
  let c2 = if bytes-len r2 == 16 then 0 else 2 in
  let c3 = if differs-at r1 r2 0 then 0 else 4 in
  let c4 = if bytes-len (random-bytes 0) == 0 then 0 else 8 in
  c1 + c2 + c3 + c4
"#,
    );
}

#[test]
fn temp_dir_is_a_nonempty_existing_path() {
    expect_ok(
        "tempdir",
        r#"

import data/bytes
import data/path
import data/string
import effect/fs
import Prims

check-exists: forall r. [IO r] Bool
check-exists = case string-from-bytes (fs-temp-dir ()) of
  None -> False
  Some s -> case fs-metadata (path-from-string s) of
    Ok m -> case file-meta-kind m of
      FileIsDirectory -> True
      _ -> False
    Err e -> False

main: [IO r] Int
main = let t = fs-temp-dir () in
  let c1 = if bytes-len t > 0 then 0 else 1 in
  let c2 = if check-exists () then 0 else 2 in
  c1 + c2
"#,
    );
}

#[test]
fn fs_mkdir_creates_a_directory_and_a_nested_chain() {
    let dir = scratch("mkdir");
    let src = r#"

import data/list
import data/path
import data/string
import effect/fs
import Prims

contains: String -> List String -> Bool
contains s xs = case xs of
  Nil -> False
  Cons y ys -> if y == s then True else contains s ys

in-list: forall r. Path -> String -> [IO r] Bool
in-list d name = case fs-list d of
  Err e -> False
  Ok names -> contains name names

main: [IO r] Int
main = let dir = path-from-string __DIR__ in
  let sub = path-join dir (path-from-string "sub") in
  let mk1 = fs-mkdir (string-to-bytes (path-to-string sub)) False in
  let c1 = if mk1 == 0 then 0 else 1 in
  let c2 = if in-list dir "sub" then 0 else 2 in
  let nest = path-join sub (path-from-string "a/b/c") in
  let mk2 = fs-mkdir (string-to-bytes (path-to-string nest)) True in
  let c3 = if mk2 == 0 then 0 else 4 in
  let mk3 = fs-mkdir (string-to-bytes (path-to-string sub)) False in
  let c4 = if mk3 == -3 then 0 else 8 in
  let mk4 = fs-mkdir (string-to-bytes (path-to-string nest)) True in
  let c5 = if mk4 == 0 then 0 else 16 in
  c1 + c2 + c3 + c4 + c5
"#;
    expect_ok("mkdir", src.replace("__DIR__", &lit(&dir)).as_str());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fs_remove_deletes_a_file_and_subtree_and_missing_is_notfound() {
    let dir = scratch("remove");
    let src = r#"

import data/path
import data/string
import effect/fs
import Prims

gone: forall r. Path -> [IO r] Bool
gone p = case fs-metadata p of
  Ok m -> False
  Err e -> case e of
    NotFound -> True
    _ -> False

wrote: forall r. Path -> [IO r] Bool
wrote p = case fs-write p (string-to-bytes "hi") of
  Ok _ -> True
  Err e -> False

main: [IO r] Int
main = let dir = path-from-string __DIR__ in
  let f = path-join dir (path-from-string "f.txt") in
  let c0 = if wrote f then 0 else 32 in
  let rm1 = fs-remove (string-to-bytes (path-to-string f)) False in
  let c1 = if rm1 == 0 then 0 else 1 in
  let c2 = if gone f then 0 else 2 in
  let sub = path-join dir (path-from-string "sub") in
  let deep = path-join sub (path-from-string "deep") in
  let mk = fs-mkdir (string-to-bytes (path-to-string deep)) True in
  let rm2 = fs-remove (string-to-bytes (path-to-string sub)) True in
  let c3 = if rm2 == 0 then 0 else 4 in
  let c4 = if gone sub then 0 else 8 in
  let miss = path-join dir (path-from-string "nope") in
  let rm3 = fs-remove (string-to-bytes (path-to-string miss)) False in
  let c5 = if rm3 == -1 then 0 else 16 in
  c0 + c1 + c2 + c3 + c4 + c5
"#;
    expect_ok("remove", src.replace("__DIR__", &lit(&dir)).as_str());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn signal_zero_to_the_current_process_succeeds() {
    expect_ok(
        "signal",
        r#"

import data/bytes
import data/list
import data/nat
import data/path
import effect/process
import Prims

is-digit: Nat -> Bool
is-digit c = if c >= 48 then c <= 57 else False

digits-nat: (i <= bytes-len b) => (b: Bytes) -> (i: Nat) -> Nat -> Nat
digits-nat b i acc = case i == bytes-len b of
  True -> acc
  False -> case is-digit (bytes-get b i) of
    True -> digits-nat b (i + 1) (acc * 10 + (bytes-get b i % 16))
    False -> acc

#[diverges]
self-pid: forall r. Path -> [IO r] Nat
self-pid sh = case process-run (command sh (Cons "-c" (Cons "echo $PPID" Nil))) "" of
  Err e -> 0
  Ok p -> case p of
    (code, out) -> digits-nat out 0 0

#[diverges]
main: [IO r] Int
main = let pid = self-pid (path-from-string "/bin/sh") in
  let c1 = if pid > 0 then 0 else 1 in
  let c2 = case checked-nat-to-i64 pid of
        Some p -> if signal-send p 0 == 0 then 0 else 2
        None -> 2 in
  c1 + c2
"#,
    );
}
