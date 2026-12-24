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
    assert!(bare.stdout.is_empty(), "{}", bare.stdout);
    assert!(bare.stderr.contains("Usage:") && bare.stderr.contains("--help"), "{}", bare.stderr);

    let bad = bare_run(&s.compiler, s.temp.path(), &["--definitely-unknown-flag"]);
    bad.code(1);
    assert!(bad.stdout.is_empty(), "{}", bad.stdout);
    assert!(bad.stderr.contains("--help"), "{}", bad.stderr);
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

#[test]
fn native_help_and_first_program_use_the_same_stage_inputs() {
    let s = Suite::new();
    let chapter = fs::read_to_string(s.root.join("learn/01-first-program.md")).unwrap();
    let example = chapter.split_once("```cinch\n").unwrap().1.split_once("```").unwrap().0;
    let src = s.source("main.cinch", example);
    bare_run(&s.compiler, s.temp.path(), &["--check", "main.cinch", "check"]).code(0);
    for command in ["build", "run"] {
        for args in [[command, "--help"], ["help", command]] {
            let help = bare_run(&s.compiler, s.temp.path(), &args);
            help.code(0);
            help.has(&format!("--objects CONFIG {command}"));
            help.has("libcinchruntime.a");
            help.has("PREFIX.exe");
        }
        s.run(&[], command, &["--clang", &clang()], &src, "answer").code(0);
        assert!(Command::new(s.path("answer.exe")).status().unwrap().success());
    }
}

#[test]
fn timed_type_check_reports_numeric_phases_and_preserves_read_order() {
    let s = Suite::new();
    let chapter = fs::read_to_string(s.root.join("learn/01-first-program.md")).unwrap();
    let example = chapter.split_once("```cinch\n").unwrap().1.split_once("```").unwrap().0;
    s.source("main.cinch", example);
    let timed = |cpk: &str, source: &str| {
        bare_run(
            &s.compiler,
            s.temp.path(),
            &["--time-check-types", "--interfaces", cpk, source, "timed"],
        )
    };
    timed("absent.cpk", "absent.cinch").code(2);
    timed("absent.cpk", "main.cinch").code(7);
    let run = timed("base.cpk", "main.cinch");
    run.code(0);
    let report = run.json();
    for field in ["open_ns", "decode_ns", "validate_ns", "parse_ns", "check_ns"] {
        assert!(report.get_u64(field).is_some(), "{field}: {}", run.stdout);
    }
}
