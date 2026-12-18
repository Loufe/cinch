//! Slice 7: mockable `#[direct]` capability effects with linear handles and
//! `Throw` residual effects.

mod common;

use std::process::Command;

fn run_program(tag: &str, source: &str) -> i32 {
    let dir = common::project(tag, &[("Main.cinch", source)]);
    let exe = common::build(&dir, "Main.cinch", "prog").expect("build direct-effect program");
    let out = Command::new(&exe)
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_RC_DEBUG", "1")
        .output()
        .expect("run direct-effect program");
    out.status.code().expect("exit code")
}

#[test]
fn mock_sql_direct_effect_commits_and_propagates_throw() {
    let source = common::cinch_corpus::source(
        "direct_effects",
        "mock_sql_direct_effect_commits_and_propagates_throw",
    );
    assert_eq!(run_program("direct-sql", source), 17);
}

#[test]
fn mock_file_direct_effect_runs_and_rethrows() {
    let source = common::cinch_corpus::source("direct_effects", "mock_file_direct_effect_runs_and_rethrows");
    assert_eq!(run_program("direct-file", source), 17);
}

#[test]
fn mock_fs_direct_effect_runs_and_rethrows() {
    let source = common::cinch_corpus::source("direct_effects", "mock_fs_direct_effect_runs_and_rethrows");
    assert_eq!(run_program("direct-fs", source), 17);
}

#[test]
fn mock_pty_direct_effect_runs_and_rethrows() {
    let source = common::cinch_corpus::source("direct_effects", "mock_pty_direct_effect_runs_and_rethrows");
    assert_eq!(run_program("direct-pty", source), 17);
}

#[test]
fn mock_net_direct_effect_runs_and_rethrows() {
    let source = common::cinch_corpus::source("direct_effects", "mock_net_direct_effect_runs_and_rethrows");
    assert_eq!(run_program("direct-net", source), 17);
}

#[test]
fn with_file_commits_and_closes_on_throw() {
    let source = common::cinch_corpus::source("direct_effects", "with_file_commits_and_closes_on_throw");
    assert_eq!(run_program("direct-with-file", source), 17);
}

#[test]
fn with_fs_file_commits_and_closes_on_throw() {
    let source = common::cinch_corpus::source("direct_effects", "with_fs_file_commits_and_closes_on_throw");
    assert_eq!(run_program("direct-with-fs-file", source), 17);
}
