//! Platform externs and published digest vectors through the standard library.

mod common;

use cinch::driver::Mode;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The intrinsics under test, as the prelude will declare them.
fn prims_src() -> &'static str {
    common::cinch_corpus::source("runtime_prims", "prims")
}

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
    std::fs::write(dir.join("Prims.cinch"), prims_src()).expect("write Prims");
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
    let source = common::cinch_corpus::source("runtime_prims", "crypto_digests_match_published_vectors");
    // Recycle intermediate blocks in the million-byte vectors. Keeping every
    // freed block in quarantine measures cumulative allocation, not peak use.
    let (code, output) = common::source_frontend::run_project_source_io(
        source, &[], &[("CINCH_RC_DEBUG", "0")],
    ).unwrap();
    assert_eq!(code, 0, "{output}");
}

#[test]
fn random_bytes_have_the_requested_length_and_differ() {
    expect_ok(
        "random",
        common::cinch_corpus::source("runtime_prims", "random_bytes_have_the_requested_length_and_differ"),
    );
}

#[test]
fn temp_dir_is_a_nonempty_existing_path() {
    expect_ok(
        "tempdir",
        common::cinch_corpus::source("runtime_prims", "temp_dir_is_a_nonempty_existing_path"),
    );
}

#[test]
fn fs_mkdir_creates_a_directory_and_a_nested_chain() {
    let dir = scratch("mkdir");
    let src = common::cinch_corpus::source("runtime_prims", "fs_mkdir_creates_a_directory_and_a_nested_chain");
    expect_ok("mkdir", src.replace("__DIR__", &lit(&dir)).as_str());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fs_remove_deletes_a_file_and_subtree_and_missing_is_notfound() {
    let dir = scratch("remove");
    let src = common::cinch_corpus::source("runtime_prims", "fs_remove_deletes_a_file_and_subtree_and_missing_is_notfound");
    expect_ok("remove", src.replace("__DIR__", &lit(&dir)).as_str());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn signal_zero_to_the_current_process_succeeds() {
    expect_ok(
        "signal",
        common::cinch_corpus::source("runtime_prims", "signal_zero_to_the_current_process_succeeds"),
    );
}
