//! Slice 4: `using`, `Dispose`, and scoped resource cleanup.
//!
//! Routed through `common::source_frontend` and `common::build` so the seed
//! and the self-hosted Stage 3 compiler share the same path matrix: normal
//! exit, early `Throw`, early `%1` consumption plus `Throw`, nested LIFO
//! cleanup, default `Dispose`, and continuing-branch mismatch refusal.

mod common;

use common::source_frontend::check_sources;
use std::process::Command;

fn expect_err(name: &str, src: &str, needles_any: &[&str]) {
    match check_sources(src, name) {
        Ok(()) => panic!("{name}: expected a compile error matching one of {needles_any:?}, but checked"),
        Err(e) => assert!(
            needles_any.iter().any(|n| e.contains(n)),
            "{name}: error {e:?} did not contain any of {needles_any:?}"
        ),
    }
}

fn run_program(tag: &str, source: &str) -> i32 {
    let dir = common::project(tag, &[("Main.cinch", source)]);
    let exe = common::build(&dir, "Main.cinch", "prog").expect("build using program");
    let out = Command::new(&exe)
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_RC_DEBUG", "1")
        .output()
        .expect("run using program");
    assert!(
        out.status.success() || out.status.code().is_some(),
        "program did not return an exit code"
    );
    out.status.code().expect("exit code")
}

#[test]
fn using_releases_after_explicit_borrow() {
    let source = common::cinch_corpus::source("using_resources", "using_releases_after_explicit_borrow");
    let (exit, output) = common::source_frontend::run_project_source_io(source, &[], &[])
        .expect("run borrowed resource program");
    assert_eq!(exit, 0);
    assert_eq!(output, "released\n");
}

#[test]
fn using_runs_normal_cleanup_in_lifo_order() {
    let source = common::cinch_corpus::source("using_resources", "using_runs_normal_cleanup_in_lifo_order");
    assert_eq!(run_program("using-lifo", source), 1);
}

#[test]
fn using_runs_cleanup_on_early_throw() {
    let source = common::cinch_corpus::source("using_resources", "using_runs_cleanup_on_early_throw");
    assert_eq!(run_program("using-early-throw", source), 1);
}

#[test]
fn using_elides_cleanup_after_early_consume_before_throw() {
    let source = common::cinch_corpus::source(
        "using_resources",
        "using_elides_cleanup_after_early_consume_before_throw",
    );
    assert_eq!(run_program("using-early-consume-throw", source), 0);
}

#[test]
fn partial_rethrow_preserves_only_completed_unwind_cleanups_in_lifo_order() {
    let source = common::cinch_corpus::source(
        "using_resources",
        "partial_rethrow_preserves_only_completed_unwind_cleanups_in_lifo_order",
    );
    assert_eq!(run_program("using-receipts", source), 7);
}

#[test]
fn using_accepts_default_dispose_instance() {
    let source = common::cinch_corpus::source("using_resources", "using_accepts_default_dispose_instance");
    check_sources(source, "using-default-dispose").expect("default Dispose cleanup checks");
}

#[test]
fn using_rejects_continuing_branch_consumption_mismatch() {
    let source = common::cinch_corpus::source(
        "using_resources",
        "using_rejects_continuing_branch_consumption_mismatch",
    );
    expect_err(
        "using-branch-mismatch",
        source,
        &["using resource", "continuing paths"],
    );
}

#[test]
fn using_checks_the_generated_cleanup_call() {
    for (name, src, expected) in [
        (
            "argument",
            common::cinch_corpus::source("using_resources", "using_checks_the_generated_cleanup_call"),
            "Bool",
        ),
        (
            "result",
            common::cinch_corpus::source("using_resources", "using_checks_the_generated_cleanup_call_2"),
            "Unit",
        ),
        (
            "abort",
            common::cinch_corpus::source("using_resources", "using_checks_the_generated_cleanup_call_3"),
            "Direct",
        ),
    ] {
        expect_err(&format!("using-invalid-{name}"), src, &[expected]);
    }
}

#[test]
fn bracket_distinguishes_acquisition_body_and_commit_failures() {
    let source = common::cinch_corpus::source(
        "using_resources",
        "bracket_distinguishes_acquisition_body_and_commit_failures",
    );
    assert_eq!(run_program("bracket-exits", source), 15);
}

#[test]
fn unwind_cleanup_can_handle_a_nested_throw_without_losing_the_original() {
    let source = common::cinch_corpus::source(
        "using_resources",
        "unwind_cleanup_can_handle_a_nested_throw_without_losing_the_original",
    );
    assert_eq!(run_program("using-nested-abort", source), 73);
}

#[test]
fn using_releases_before_cancelled_task_is_joined() {
    let source = common::cinch_corpus::source(
        "using_resources",
        "using_releases_before_cancelled_task_is_joined",
    );
    assert_eq!(run_program("using-cancel", source), 7);
}

#[test]
fn bracket_keeps_cleanup_effects_independent() {
    let source = common::cinch_corpus::source("using_resources", "bracket_keeps_cleanup_effects_independent");
    assert_eq!(run_program("bracket-independent", source), 42);
}

#[test]
fn independent_row_tails_cannot_discard_the_second_effect() {
    let source = common::cinch_corpus::source(
        "using_resources",
        "independent_row_tails_cannot_discard_the_second_effect",
    );
    expect_err("using-row-loss", source, &["effect rows do not match", "effect inclusion"]);
}
