//! A strict prefix may be consumed after an intervening effect.
mod common;

use common::cinch_corpus::{project_files, source};
use std::process::Command;

fn run(case: &str, renamed: bool, output: &[u8]) -> (String, usize) {
    let files = project_files("partial_prefix", source("partial_prefix", case));
    let inputs: Vec<_> = files
        .iter()
        .map(|(name, text)| {
            let code = if renamed {
                text.replace("combine", "append-digit")
                    .replace("choose", "make-step")
                    .replace("select", "publish-one")
                    .replace("trial", "evaluate")
            } else {
                text.to_string()
            };
            (*name, code)
        })
        .collect();
    let refs: Vec<_> = inputs.iter().map(|(p, s)| (*p, s.as_str())).collect();
    let dir = common::project("partial_prefix", &refs);
    let exe = dir.join("program");
    let profile = cinch::core::TargetProfile::native();
    assert_eq!(
        common::build_executable_with_profile(&dir, "Main.cinch", &exe, &profile).unwrap(),
        0
    );
    let out = Command::new(&exe)
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_RC_DEBUG", "1")
        .env("CINCH_ALLOC_STATS", "1")
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success() && log.contains("leaked=0"),
        "{case}: {log}"
    );
    assert_eq!(out.stdout, output, "{case}");
    let count = log
        .split_once("header-blocks=")
        .unwrap()
        .1
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let ir = std::fs::read_to_string(exe.with_extension("ll")).unwrap();
    common::cleanup(&dir);
    (ir, count)
}

fn worker<'a>(ir: &'a str, name: &str) -> &'a str {
    ir.split("\ndefine ")
        .skip(1)
        .find(|body| body.lines().next().unwrap().contains(name))
        .unwrap_or_else(|| panic!("missing {name}"))
        .split_once("\n}")
        .unwrap()
        .0
}

#[test]
fn effect_between_arguments() {
    for renamed in [false, true] {
        let (actual, blocks) = run("ordered", renamed, b"abc");
        let (direct, expected) = run("direct", renamed, b"abc");
        let (escape, published) = run("escape", renamed, b"");
        let (over, _) = run("over", renamed, b"ac");
        if common::external_frontend::configured().unwrap().is_none() {
            continue;
        }
        let name = if renamed { ".evaluate" } else { ".trial" };
        let body = worker(&actual, name);
        assert_eq!(blocks, expected);
        assert_eq!(body, worker(&direct, name));
        assert!(!body.contains("@__apply"), "{body}");
        let target = if renamed { "append-digit" } else { "combine" };
        let encoded: String = format!("fixture/worker.{target}")
            .bytes()
            .map(|b| format!("\\{b:02X}"))
            .collect();
        assert_eq!(body.matches(&encoded).count(), 1, "{body}");
        let selector = if renamed { ".publish$2done" } else { ".select" };
        assert!(published > 0 && worker(&escape, selector).contains("@__apply"));
        assert_eq!(worker(&over, name).matches("@__apply").count(), 1);
    }
}
