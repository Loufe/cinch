use std::path::PathBuf;
use std::process::Command;

fn build(case: &str, flags: &[&str], expected: Option<i32>) -> String {
    compile(case, flags, expected.ok_or("unresolved function target"))
}

fn compile(case: &str, flags: &[&str], expected: Result<i32, &str>) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let exe = std::env::temp_dir().join(format!("stage4-{case}-{}-{id}", std::process::id()));
    let out = Command::new(env!("CARGO_BIN_EXE_cinch-stage4"))
        .arg("build")
        .arg(root.join(format!("seed/tests/cinch/stage4_build/{case}.cinch")))
        .args(flags)
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    if let Ok(code) = expected {
        assert!(out.status.success(), "{case}: {err}");
        let status = Command::new(&exe).status().unwrap();
        std::fs::remove_file(&exe).unwrap();
        assert_eq!(status.code(), Some(code), "{case}");
    } else {
        assert!(!out.status.success(), "accepted {case}");
        assert!(err.contains(expected.unwrap_err()), "{case}: {err}");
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
#[cfg(not(debug_assertions))]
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
#[test]
fn imported_bytes() {
    let report = build("bytes", &[], Some(42));
    assert!(report.contains(" mods, "), "{report}");
}
#[test]
fn discovers_each_dependency_once_and_preserves_token_offsets() {
    use cinch_stage4::{cpu_lex::lex_and_split_cpu, slab::imports, target::TargetKind};
    use std::collections::HashSet;
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let input = root.join("seed/tests/cinch/stage4_build/bytes.cinch");
    let (sources, tokens) =
        imports::load(&[("Main".into(), input)], TargetKind::host_default()).unwrap();
    let names: HashSet<_> = sources.files.iter().map(|f| f.mod_name.as_str()).collect();
    assert_eq!(names.len(), sources.files.len());
    assert!(names.contains("data/bytes"));
    assert!(names.contains("prim/machine")); // transitive
    assert!(!names.contains("prelude"));
    let full = lex_and_split_cpu(&sources);
    assert_eq!(tokens.off, full.off);
    assert_eq!(tokens.decls, full.decls);
    assert_eq!(tokens.mod_tok_ranges, full.mod_tok_ranges);
    assert_eq!(tokens.mod_decl_ranges, full.mod_decl_ranges);
}

#[cfg(not(debug_assertions))]
#[test]
#[ignore = "release benchmark: run explicitly with --ignored --nocapture"]
fn bytes_build_cost() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packages/stdlib");
    for _ in 0..3 {
        print!("imports: {}", build("bytes", &[], Some(42)));
        print!(
            "full: {}",
            build("bytes", &[root.to_str().unwrap()], Some(42))
        );
    }
}
#[test]
fn missing_manifest_entry_names_the_import_and_emits_nothing() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = std::env::temp_dir().join(format!("stage4-empty-base-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let manifest = dir.join("package.toml");
    std::fs::write(&manifest, "modules = []\n").unwrap();
    let exe = dir.join("app");
    let out = Command::new(env!("CARGO_BIN_EXE_cinch-stage4"))
        .env("CINCH_BASE", &dir)
        .arg("build")
        .arg(root.join("seed/tests/cinch/stage4_build/bytes.cinch"))
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("import data/bytes"));
    assert!(!exe.exists());
    std::fs::remove_file(manifest).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
#[test]
fn byte_literals_are_mutable_and_distinct_from_lists() {
    build("byte_list", &[], Some(42));
    build("byte_literal", &[], Some(42));
}
#[test]
fn invalid_bytes_and_unsupported_llvm_buffers_do_not_emit_executables() {
    compile("byte_bool", &[], Err("expected a U8 element"));
    for case in ["byte_range", "byte_negative"] {
        compile(case, &[], Err("out of range for U8"));
    }
    compile(
        "byte_literal",
        &["--release"],
        Err("does not support byte buffers"),
    );
}
/// One contiguous constant and one owned buffer, not 65,536 cons cells or
/// individual stores. Measure compilation separately from fixture creation.
#[cfg(not(debug_assertions))]
#[test]
#[ignore = "release benchmark: run with --ignored --nocapture"]
fn large_byte_literal() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let template =
        std::fs::read_to_string(root.join("seed/tests/cinch/stage4_build/byte_load.cinch"))
            .unwrap();
    let input = std::env::temp_dir().join(format!("stage4-load-{}.cinch", std::process::id()));
    let output = input.with_extension("exe");
    let mut elements = "255,".repeat(65_536);
    elements.pop();
    std::fs::write(&input, template.replace("{{elements}}", &elements)).unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_cinch-stage4"))
        .arg("build")
        .arg(&input)
        .arg("-o")
        .arg(&output)
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(Command::new(&output).status().unwrap().code(), Some(42));
    std::fs::remove_file(input).unwrap();
    std::fs::remove_file(output).unwrap();
}

#[test]
fn rejects_conflicting_literal_layouts_through_aliases_in_either_order() {
    for case in ["mixed_bytes_first", "mixed_list_first", "mixed_pattern"] {
        compile(case, &[], Err("expected Bytes, found a list"));
    }
}
