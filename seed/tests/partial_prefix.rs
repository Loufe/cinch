//! A strict prefix may be consumed after an intervening effect.
mod common;

use common::cinch_corpus::{project_files, source};
use std::process::Command;

fn run(suite: &str, case: &str, renamed: bool, output: &[u8]) -> (String, usize) {
    let files = project_files(suite, source(suite, case));
    let inputs: Vec<_> = files
        .iter()
        .map(|(name, text)| {
            let code = if renamed {
                text.replace("combine", "append-digit")
                    .replace("choose", "make-step")
                    .replace("select", "publish-one")
                    .replace("trial", "evaluate")
                    .replace("digits", "assemble-number")
                    .replace("factory", "prepare")
                    .replace("callback", "step")
                    .replace("consume", "finish")
                    .replace("relay", "forward")
            } else {
                text.to_string()
            };
            (*name, code)
        })
        .collect();
    let refs: Vec<_> = inputs.iter().map(|(p, s)| (*p, s.as_str())).collect();
    let dir = common::project(suite, &refs);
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
        let (actual, blocks) = run("partial_prefix", "ordered", renamed, b"abc");
        let (direct, expected) = run("partial_prefix", "direct", renamed, b"abc");
        let (escape, published) = run("partial_prefix", "escape", renamed, b"");
        let (over, _) = run("partial_prefix", "over", renamed, b"ac");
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
        // The selector now inlines. Each branch still builds a real
        // partial and the two returned closures survive to their calls.
        assert_eq!(published, 3);
        assert_eq!(
            worker(&escape, ".main.lambda").matches("@__apply").count(),
            4
        );
        assert_eq!(worker(&over, name).matches("@__apply").count(), 1);
    }
}

#[test]
fn callback_saturation_through_combinators() {
    for renamed in [false, true] {
        let (actual, blocks) = run("uncurry", "ordered", renamed, b"abc");
        let (direct, expected) = run("uncurry", "direct", renamed, b"abc");
        let (escape, _) = run("uncurry", "escape", renamed, b"");
        let (over, extra) = run("uncurry", "over", renamed, b"abc");
        if common::external_frontend::configured().unwrap().is_none() {
            continue;
        }
        let name = if renamed { ".finish" } else { ".consume" };
        let body = worker(&actual, name);
        assert_eq!(blocks, expected);
        assert_eq!(body, worker(&direct, name));
        assert!(!body.contains("@__apply"), "{body}");
        let target = if renamed { "assemble-number" } else { "digits" };
        let encoded: String = format!("fixture/worker.{target}")
            .bytes()
            .map(|b| format!("\\{b:02X}"))
            .collect();
        assert_eq!(body.matches(&encoded).count(), 1, "{body}");
        assert!(extra > blocks);
        assert_eq!(worker(&over, name).matches("@__apply").count(), 1);
        let trial = if renamed { ".evaluate" } else { ".trial" };
        // Two captures, one stored partial, then both returned aliases.
        let escape_applies = worker(&escape, trial).matches("@__apply").count();
        assert!((4..=5).contains(&escape_applies), "unexpected apply count {escape_applies}");
    }
}

#[test]
fn raise_through_returning_wrappers() {
    for renamed in [false, true] {
        let (actual, blocks) = run("raising", "ordered", renamed, b"abc");
        let (direct, expected) = run("raising", "direct", renamed, b"abc");
        let (escape, shared) = run("raising", "escape", renamed, b"");
        let (over, extra) = run("raising", "over", renamed, b"abc");
        if common::external_frontend::configured().unwrap().is_none() {
            continue;
        }
        let name = if renamed { ".evaluate" } else { ".trial" };
        let body = worker(&actual, name);
        let entry = |target: &str| {
            let encoded: String = format!("fixture/worker.{target}")
                .bytes()
                .map(|b| format!("\\{b:02X}"))
                .collect();
            format!("call i64 @\"{encoded}")
        };
        let digits = entry(if renamed { "assemble-number" } else { "digits" });
        assert_eq!(blocks, expected);
        for code in [body, worker(&direct, name)] {
            assert!(!code.contains("@__apply"), "{code}");
            assert_eq!(code.matches(&digits).count(), 1, "{code}");
        }
        // The factory has already entered by the second write.
        let factory = entry(if renamed { "prepare" } else { "factory" });
        let over_body = worker(&over, name);
        let (before, after) = over_body.split_once(&factory).unwrap();
        assert_eq!(before.matches(".ioWrite").count(), 1);
        assert_eq!(after.matches(".ioWrite").count(), 2);
        assert!(extra > blocks);
        assert!((3..=4).contains(&shared), "unexpected shared block count {shared}");
        assert!(worker(&escape, name).matches("@__apply").count() >= 2);
    }
}

#[test]
fn local_chained_forwarder_and_case_selective_scalarization() {
    let (ir, blocks) = run("partial_prefix", "local_chained_case", false, b"abc");
    if common::external_frontend::configured().unwrap().is_none() {
        return;
    }
    let chained = worker(&ir, ".chained$2dlocal");
    assert!(!chained.contains("@__apply"), "{chained}");
    assert!(
        !chained.contains("alloc.closure") && !chained.contains("cinch_alloc_shaped"),
        "{chained}"
    );
    // Neither `chained-local` nor non-escaping `branch-case` arms 0 and 1
    // materialize any heap closure block (`to-bytes` of 1-byte literals is
    // small/inline or static; verify `branch-case` only allocates on arm 2).
    let case_fn = worker(&ir, ".branch$2dcase");
    assert_eq!(
        case_fn.matches("alloc.closure").count() + case_fn.matches("cinch_alloc_shaped").count(),
        1,
        "branch-case must materialize the partial closure only on the escaping arm:\n{case_fn}\nblocks={blocks}"
    );
}
