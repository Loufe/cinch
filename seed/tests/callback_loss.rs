//! Verify `--lss-stats` reports actionable `lss first-loss:` diagnostics (CT-199).
mod common;

use common::cinch_corpus::source;
use std::process::Command;

#[test]
fn lss_stats_reports_case_budget_and_indirect_escape_first_loss() {
    let Some(frontend) = common::external_frontend::configured().unwrap() else {
        return;
    };
    let objects = std::env::var_os("CINCH_TEST_OBJECTS").unwrap();

    for (case, needle) in [
        ("budget_case", "lss first-loss: budget at=case in="),
        ("escape_indirect", "lss first-loss: escape at=indirect arg=1 target="),
    ] {
        let dir = common::project("callback_loss", &[("Main.cinch", source("callback_loss", case))]);
        let out = Command::new(&frontend.compiler)
            .current_dir(&dir)
            .args(["--emit-ir", "--lss-stats", "--interfaces"])
            .arg(&frontend.interfaces)
            .arg("--objects")
            .arg(&objects)
            .args(["Main.cinch", "out.ll"])
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{case} failed: {stdout}\n{stderr}");
        assert!(
            stdout.contains("lss stats:") && stdout.contains(needle),
            "{case} missing `{needle}` in:\n{stdout}"
        );
        common::cleanup(&dir);
    }
}
