//! An owned input must reach its last call without a temporary second owner.
mod common;

use cinch::core::TargetProfile;
use std::process::Command;

fn run(case: &str, expected: i32) -> u64 {
    let source = common::cinch_corpus::source("last_use_call", case);
    let dir = common::project(case, &[("Main.cinch", source)]);
    let exe = common::build_executable(&dir, "Main.cinch", "program").expect("build fixture");
    let output = Command::new(exe)
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_RC_DEBUG", "1")
        .env("CINCH_ALLOC_STATS", "1")
        .output()
        .expect("run fixture");
    common::cleanup(&dir);
    let err = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(expected), "{case}: {err}");
    assert!(err.contains("leaked=0"), "{case}: {err}");
    err.split_whitespace()
        .find_map(|field| field.strip_prefix("bytes="))
        .expect("allocation statistics")
        .parse()
        .unwrap()
}

fn worker<'a>(ir: &'a str, name: &str) -> &'a str {
    ir.split("\ndefine ")
        .find(|f| f.lines().next().unwrap_or("").contains(name))
        .unwrap_or_else(|| panic!("missing {name}"))
        .split("\n}")
        .next()
        .unwrap()
}

#[test]
fn transfers_table_and_fields() {
    run("table", 0);
    if std::env::var_os("CINCH_TEST_COMPILER").is_none() {
        return;
    }
    let source = common::cinch_corpus::source("last_use_call", "table");
    let ir =
        common::source_frontend::emit_project_source_ir_profile(source, &TargetProfile::native())
            .expect("emit table IR");
    let fill = worker(&ir, "Main.fill$2dplain#b");
    assert!(fill.contains("Main.push$2dplain"), "{fill}");
    assert!(
        !fill
            .lines()
            .any(|line| line.contains(".rc.") && line.contains("(i64 %arg1)")),
        "{fill}"
    );

    // The shared arm still has to retain the fields before dropping the
    // old record. Only the calls after the join must take them directly.
    let push = worker(&ir, "Main.push$2dplain");
    let (_, joined) = push.split_once("\nresetjoin").expect("reset join");
    assert_eq!(joined.matches(" = call i64 ").count(), 2, "{joined}");
    assert!(
        !joined
            .lines()
            .any(|line| line.contains(".rc.") && line.contains("(i64 %v")),
        "{joined}"
    );
}

#[test]
fn preserves_live_aliases_and_captures() {
    run("paths", 42);
    if std::env::var_os("CINCH_TEST_COMPILER").is_some() {
        let source = common::cinch_corpus::source("last_use_call", "paths");
        let ir = common::source_frontend::emit_project_source_ir_profile(
            source,
            &TargetProfile::native(),
        )
        .unwrap();
        for (name, callee) in [("via$2dlet", "append"), ("via$2dcase", "last$2delement")] {
            let body = worker(&ir, &format!("Main.{name}"));
            assert!(body.contains(&format!("Main.{callee}")), "{body}");
            assert!(
                !body
                    .lines()
                    .any(|line| line.contains(".rc.") && line.contains("(i64 %arg0)")),
                "{body}"
            );
        }
    }
}

#[test]
fn two_column_fill_reuses_slots() {
    let bytes = run("fill", 42);
    // Copying both growing stores at each of 2048 pushes costs over 32 MiB.
    // Leave room for list cells, boxed elements and geometric capacity growth.
    if std::env::var_os("CINCH_TEST_COMPILER").is_some() {
        assert!(bytes < 2 * 1024 * 1024, "copied the columns: {bytes} bytes");
    }
}

#[test]
fn owns_buffer_across_resume() {
    run("resume", 42);
}

#[test]
fn specialized_workers_preserve_arguments_across_resume() {
    run("specialized_resume", 42);
}

#[test]
fn conditional_returns_transfer_the_selected_owner() {
    run("conditional", 42);
    if std::env::var_os("CINCH_TEST_COMPILER").is_none() {
        return;
    }
    let source = common::cinch_corpus::source("last_use_call", "conditional");
    let ir =
        common::source_frontend::emit_project_source_ir_profile(source, &TargetProfile::native())
            .expect("emit conditional IR");
    let body = worker(&ir, "Main.maybe$2dappend");
    // Constant flags would specialize away the branch and mask a regression.
    assert!(
        body.contains("br i1") && body.contains("Main.append"),
        "{body}"
    );
    let choose = worker(&ir, "Main.choose");
    assert!(!choose.contains(".rc.dup"), "{choose}");
    for owner in ["%arg1", "%arg2"] {
        assert_eq!(
            choose
                .lines()
                .filter(|line| line.contains(".rc.drop") && line.contains(owner))
                .count(),
            1,
            "{choose}"
        );
    }
    assert!(
        !body
            .lines()
            .any(|line| line.contains(".rc.") && line.contains("(i64 %arg0)")),
        "{body}"
    );
}
