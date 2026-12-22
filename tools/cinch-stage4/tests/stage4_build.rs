use std::path::PathBuf;
use std::process::Command;

fn build(case: &str, flags: &[&str], expected: Option<i32>) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let exe = std::env::temp_dir().join(format!("stage4-{case}-{}", std::process::id()));
    let out = Command::new(env!("CARGO_BIN_EXE_cinch-stage4"))
        .arg("build")
        .arg(root.join(format!("seed/tests/cinch/stage4_build/{case}.cinch")))
        .args(flags)
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    if let Some(code) = expected {
        assert!(out.status.success(), "{case}: {err}");
        let status = Command::new(&exe).status().unwrap();
        std::fs::remove_file(&exe).unwrap();
        assert_eq!(status.code(), Some(code), "{case}");
    } else {
        assert!(!out.status.success(), "accepted {case}");
        assert!(err.contains("unresolved function target"), "{case}: {err}");
        assert!(!exe.exists());
    }
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn rejects_unresolved_targets_before_native_or_release_emission() {
    for case in ["one", "many", "bare"] {
        build(case, &[], None);
        build(case, &["--release"], None);
    }
}

#[test]
fn local_call() {
    build("local_call", &[], Some(42));
}
/// Exercise the real compiler graph, including recursive and lifted functions.
/// Track end-to-end latency separately from correctness tests.
#[test]
#[ignore = "release benchmark: cargo test --release --test stage4_build -- --ignored --nocapture"]
fn selfhost_build() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let exe = std::env::temp_dir().join(format!("stage4-host-{}", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_cinch-stage4"))
        .arg("build")
        .arg(root.join("compiler/selfhost"))
        .arg("-o")
        .arg(&exe)
        .status()
        .unwrap();
    assert!(status.success());
    std::fs::remove_file(exe).unwrap();
}
