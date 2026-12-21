//! Regression tests for top-level Stage 3 CLI help, version, and usage (#285),
//! and fast failure on missing source before interface loading (#294).
#[path = "support/builtin_cli.rs"]
mod support;
use support::*;
use std::{fs, process::Command, time::{Duration, Instant}};

fn bare_run(compiler: &std::path::Path, dir: &std::path::Path, args: &[&str]) -> Run {
    let mut cmd = Command::new(compiler);
    cmd.args(args);
    run(&mut cmd, dir, Duration::from_secs(30))
}

#[test]
fn top_level_help_and_version_exit_zero_with_output() {
    let s = Suite::new();
    for args in [&["--help"][..], &["-h"][..], &["help"][..]] {
        let p = bare_run(&s.compiler, s.temp.path(), args);
        p.code(0);
        for needle in ["Usage:", "--check", "--emit-ir-only"] {
            p.has(needle);
        }
    }
    for args in [&["--version"][..], &["-V"][..], &["version"][..]] {
        let p = bare_run(&s.compiler, s.temp.path(), args);
        p.code(0);
        assert!(
            p.stdout.starts_with("cinch "),
            "expected version starting with 'cinch ', got: {:?}",
            p.stdout
        );
    }
}

#[test]
fn bare_invocation_and_unknown_flag_print_usage_and_exit_one() {
    let s = Suite::new();
    let bare = bare_run(&s.compiler, s.temp.path(), &[]);
    bare.code(1);
    bare.has("Usage:");
    bare.has("--help");

    let bad = bare_run(&s.compiler, s.temp.path(), &["--definitely-unknown-flag"]);
    bad.code(1);
    bad.has("--help");
}

#[test]
fn missing_source_fails_before_loading_interfaces() {
    let s = Suite::new();
    let missing = s.path("Missing.cinch");
    let valid = s.source("Valid.cinch", "main: Int\nmain = 0\n");
    let bad_manifest = s.path("invalid-interfaces.json");
    fs::write(&bad_manifest, "{\"schema\":99,\"interfaces\":[]}").unwrap();

    // Warm up once against the binary so dynamic loader cache is hot.
    let _ = bare_run(&s.compiler, s.temp.path(), &["--version"]);

    // Missing source with an invalid manifest must fail with exit 2 (not 7),
    // proving the source file is opened before loading/validating interfaces.
    let out_missing_bad = s.path("missing_bad_out");
    let p_missing_bad = bare_run(
        &s.compiler,
        s.temp.path(),
        &[
            "--check-types",
            "--interfaces",
            bad_manifest.to_str().unwrap(),
            missing.to_str().unwrap(),
            out_missing_bad.to_str().unwrap(),
        ],
    );
    p_missing_bad.code(2);

    let interfaces = s.temp.path().join("base.cpk");
    let out_missing = s.path("missing_out");
    let t0 = Instant::now();
    let p_missing = bare_run(
        &s.compiler,
        s.temp.path(),
        &[
            "--check-types",
            "--interfaces",
            interfaces.to_str().unwrap(),
            missing.to_str().unwrap(),
            out_missing.to_str().unwrap(),
        ],
    );
    let elapsed = t0.elapsed();
    p_missing.code(2);
    assert!(
        elapsed < Duration::from_millis(2000),
        "expected missing source to fail before loading interfaces (<2000ms), took {elapsed:?}"
    );

    // A valid source with an invalid manifest must still fail with exit 7.
    let out_invalid = s.path("invalid_out");
    let p_invalid = bare_run(
        &s.compiler,
        s.temp.path(),
        &[
            "--check-types",
            "--interfaces",
            bad_manifest.to_str().unwrap(),
            valid.to_str().unwrap(),
            out_invalid.to_str().unwrap(),
        ],
    );
    p_invalid.code(7);
}
