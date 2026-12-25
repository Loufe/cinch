//! CT-207/208. The seed checks behavior. Stage 3 additionally checks the
//! pre-LLVM worker graph against a separately compiled provider.
mod common;
#[path = "common/separate_provider.rs"]
mod separate_provider;

use common::cinch_corpus::source;
use std::{fs, path::Path, process::Command};

fn rename(text: &str, renamed: bool) -> String {
    if !renamed {
        return text.to_owned();
    }
    text.replace("Amber", "Gold")
        .replace("Blue", "Violet")
        .replace("Bundle", "Parcel")
        .replace("Gauge", "Token")
        .replace("pick", "choose")
        .replace("extract", "unpack")
        .replace("gauge", "reading")
        .replace("measure", "mass")
        .replace("pass", "transmit")
        .replace("unknown", "invoke")
}

// Count actual definitions and incoming edges, without assuming which
// instantiation wins, or hard-coding family hash or dictionary ordinals.
fn workers<'a>(ir: &'a str, name: &str, expected_calls: &[usize]) -> Vec<&'a str> {
    let prefix = format!("@\"cinch.typed.m.Main.{name}");
    let mut calls = Vec::new();
    let mut bodies = Vec::new();
    for definition in ir.split("\ndefine ").skip(1) {
        let header = definition.lines().next().unwrap();
        let Some((_, rest)) = header.split_once(&prefix) else {
            continue;
        };
        let suffix = rest.split_once('"').unwrap().0;
        if suffix.ends_with(".app") || suffix.starts_with("$ll") {
            continue;
        }
        let edge = format!("{prefix}{suffix}\"(");
        calls.push(
            ir.lines()
                .filter(|line| line.contains("call ") && line.contains(&edge))
                .count(),
        );
        bodies.push(definition.split_once("\n}").unwrap().0);
    }
    calls.sort_unstable();
    assert_eq!(calls, expected_calls, "{name}: {bodies:#?}");
    bodies
}

fn check_ir(ir: &str, renamed: bool) {
    let check = |name: &str, calls: &[usize]| workers(ir, &rename(name, renamed), calls);

    // One boxed implementation serves both nominal types, String and
    // the provider's unknown closure. Words and tagged Int differ on drop.
    let picks = check("pick", &[1, 1, 4]);
    for op in ["rc.drop.obj(", "rc.drop("] {
        assert_eq!(picks.iter().filter(|body| body.matches(op).count() == 2).count(), 1, "{picks:#?}");
    }
    assert_eq!(picks.iter().filter(|body| !body.contains("rc.drop")).count(), 1);
    // This worker is passed by address to the provider.
    let target = format!("@\"cinch.typed.m.Main.{}\"(", rename("unknown", renamed));
    let unknown = ir
        .split("\ndefine ")
        .find(|body| body.lines().next().unwrap().contains(&target))
        .expect(&target)
        .split_once("\n}")
        .unwrap()
        .0;
    assert!(unknown.contains("@__apply.1("), "{unknown}");

    // Identical parameter layouts still dispatch different class methods.
    let methods = check("measure", &[2, 2]);
    for offset in [10, 20] {
        assert!(methods.iter().any(|body| body.contains(&format!(", i64 {offset})"))), "{methods:#?}");
    }

    // Only the live parameter can change whether copying the projected
    // field out of its box requires retaining the object.
    let extracts = check("extract", &[2, 2]);
    assert!(extracts.iter().all(|body| body.contains("rc.drop.obj(")), "{extracts:#?}");
    assert_eq!(extracts.iter().filter(|body| body.contains("rc.dup.obj(")).count(), 1, "{extracts:#?}");
    check("gauge", &[4]);
    // The other family equations yield I64 and String. Both are words,
    // but neither can stand in for the tagged Int or for each other.
    check("pass", &[1, 1, 2]);
}

fn build_and_run(dir: &Path, renamed: bool, expected: &[u8]) {
    separate_provider::build(dir, "fixture/provider.cinch");
    let output = Command::new(dir.join("program"))
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_RC_DEBUG", "1")
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success() && log.contains("leaked=0"), "{log}");
    assert_eq!(output.stdout, expected);
    if common::external_frontend::configured().unwrap().is_some() {
        check_ir(&fs::read_to_string(dir.join("program.ll")).unwrap(), renamed);
    }
}

#[test]
fn shared_workers_keep_ownership_evidence_and_unknown_callbacks() {
    let provider = source("shape_sharing", "provider");
    let via = provider.lines().find(|line| line.starts_with("via worker")).unwrap();
    let edited = provider.replace(via, source("shape_sharing", "alternate").trim());
    for renamed in [false, true] {
        let client = rename(source("shape_sharing", "client"), renamed);
        let dir = common::project(
            "shape_sharing",
            &[("Main.cinch", &client), ("fixture/provider.cinch", provider)],
        );
        build_and_run(&dir, renamed, b"12");
        // Keep the client and provider signature unchanged. The callback
        // now captures its argument instead of using a static function.
        fs::write(dir.join("fixture/provider.cinch"), &edited).unwrap();
        build_and_run(&dir, renamed, b"19");
        common::cleanup(&dir);
    }
}
