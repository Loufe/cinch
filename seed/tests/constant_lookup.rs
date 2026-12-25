//! CT-202. A pure callback's target and constant input determine the result
//! only when its environment cannot affect it.
mod common;
#[path = "common/inspection.rs"]
#[allow(dead_code)]
mod inspection;

use common::cinch_corpus::{project_files, source};
use inspection::{Graph, Kind};
use std::{cell::RefCell, collections::BTreeSet, fs, path::Path, process::Command};

fn check_lookup(ir: &str, worker: &str, targets: &[&str]) {
    let graph = Graph::parse(ir).unwrap();
    // Walk direct edges, including any borrowed worker, but ignore the
    // application stubs referenced solely by closure headers and guards.
    let root = format!("cinch.typed.m.Main.{worker}");
    let reachable = RefCell::new(BTreeSet::new());
    let calls = graph
        .inspect_where(&root, |name, _| {
            assert!(
                targets.iter().all(|target| !name.contains(&format!(".{target}"))),
                "{root} still reaches {name}"
            );
            reachable.borrow_mut().insert(name.to_owned());
            true
        })
        .unwrap();
    assert!(
        calls.iter().all(|call| !matches!(call.kind, Kind::Indirect | Kind::Partial)),
        "indirect dispatch remains in {root}: {calls:#?}"
    );
    let mut constants = BTreeSet::new();
    for site in &reachable.into_inner() {
        for (_, lines, _) in graph.blocks(site).unwrap() {
            for line in lines {
                constants.extend(
                    line.split([' ', ',', '[', ']', '(', ')'])
                        .filter_map(|s| s.parse::<i64>().ok()),
                );
            }
        }
    }
    for value in [48, 85] {
        assert!(
            constants.contains(&value),
            "missing precomputed {value} in {worker}: {constants:?}"
        );
    }
}

fn build_and_run(dir: &Path, expected: &[u8], rename: bool) {
    let exe = dir.join("program");
    assert_eq!(
        common::build_executable_with_profile(
            dir,
            "Main.cinch",
            &exe,
            &cinch::core::TargetProfile::native()
        )
        .unwrap(),
        0
    );
    let out = Command::new(&exe)
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_RC_DEBUG", "1")
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success() && log.contains("leaked=0"), "{log}");
    assert_eq!(out.stdout, expected);
    if common::external_frontend::configured().unwrap().is_some() {
        let ir = fs::read_to_string(exe.with_extension("ll")).unwrap();
        if rename {
            check_lookup(&ir, "route", &["raiseby", "multiply"]);
        } else {
            check_lookup(&ir, "dispatch", &["increase", "scale"]);
        }
    }
}

#[test]
fn precompute_only_closed_environment_independent_calls() {
    for rename in [false, true] {
        let transform = |text: &str| {
            if rename {
                text.replace("provider", "relay")
                    .replace("sample", "evaluate")
                    .replace("dispatch", "route")
                    .replace("increase", "raiseby")
                    .replace("scale", "multiply")
                    .replace("remote", "supplied")
                    .replace("through", "invoke")
            } else {
                text.to_owned()
            }
        };
        let files = project_files("constant_lookup", source("constant_lookup", "client"));
        let inputs: Vec<_> = files
            .iter()
            .map(|(p, s)| (transform(p), transform(s)))
            .collect();
        let refs: Vec<_> = inputs.iter().map(|(p, s)| (p.as_str(), s.as_str())).collect();
        let dir = common::project("constant_lookup", &refs);
        build_and_run(&dir, b"717", rename);

        // A body-only edit changes the opaque target's answer. Reuse the
        // project, module path and exact same client, including its imports.
        let path = dir.join(transform("fixture/provider.cinch"));
        let provider = fs::read_to_string(&path).unwrap();
        assert_eq!(provider.matches("700").count(), 1);
        fs::write(&path, provider.replace("700", "800")).unwrap();
        build_and_run(&dir, b"817", rename);
        common::cleanup(&dir);
    }
}
