//! CT-203. The sole True and sole False need one target comparison each.
mod common;
#[path = "common/inspection.rs"]
#[allow(dead_code)]
mod inspection;

use common::cinch_corpus::{project_files, source};
use inspection::{Graph, Kind};
use std::{cell::RefCell, fs, path::Path, process::Command};

fn check_dispatch(ir: &str, transform: &impl Fn(&str) -> String) {
    let graph = Graph::parse(ir).unwrap();
    let predicates = ["aboveeight", "abovesix", "abovenine", "isone"]
        .map(|name| format!("cinch.typed.m.Main.{}", transform(name)));
    for (entry, unique) in [
        ("single", Some("abovesix")),
        ("inverse", Some("isone")),
        ("pair", None),
    ] {
        // The driver receives these entries from the client. Include local
        // callees such as the borrowed version of the higher-order worker.
        let root = format!("cinch.typed.m.Main.{}", transform(entry));
        let reached = RefCell::new(Vec::new());
        let calls = graph
            .inspect_where(&root, |name, block| {
                assert!(
                    predicates.iter().all(|target| !name.contains(target.as_str())),
                    "{root} still reaches {name}"
                );
                reached.borrow_mut().push((name.to_owned(), block.to_owned()));
                true
            })
            .unwrap();
        assert!(
            calls.iter().all(|call| !matches!(call.kind, Kind::Indirect | Kind::Partial)),
            "indirect dispatch remains in {root}: {calls:#?}"
        );

        // A tie still needs the right result for all four targets, but
        // several correct implementations have different comparison counts.
        let Some(target) = unique else { continue };
        let mut guards = Vec::new();
        for (name, block) in reached.into_inner() {
            let (_, lines, _) = graph
                .blocks(&name)
                .unwrap()
                .into_iter()
                .find(|(label, _, _)| *label == block)
                .unwrap();
            for line in lines {
                if let Some((_, rest)) = line.split_once("ptrtoint ptr @\"cinch.typed.m.Main.") {
                    if let Some((predicate, _)) = rest.split_once(".app\" to i64") {
                        guards.push(predicate.to_owned());
                    }
                }
            }
        }
        assert_eq!(guards, [transform(target)], "{root}");
    }
}

fn build_and_run(dir: &Path, expected: &[u8], transform: &impl Fn(&str) -> String) {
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
        check_dispatch(&fs::read_to_string(exe.with_extension("ll")).unwrap(), transform);
    }
}

#[test]
fn unique_truth_and_falsehood_preserve_opaque_and_effectful_calls() {
    for rename in [false, true] {
        let transform = |text: &str| {
            if rename {
                text.replace("provider", "relay")
                    .replace("aboveeight", "larger")
                    .replace("abovesix", "accept")
                    .replace("abovenine", "greatest")
                    .replace("isone", "matchone")
                    .replace("single", "solo")
                    .replace("inverse", "opposite")
                    .replace("pair", "splitcase")
                    .replace("remote", "supplied")
                    .replace("through", "invoke")
            } else {
                text.to_owned()
            }
        };
        let files = project_files("unique_boolean", source("unique_boolean", "client"));
        let inputs: Vec<_> = files
            .iter()
            .map(|(p, s)| (transform(p), transform(s)))
            .collect();
        let refs: Vec<_> = inputs.iter().map(|(p, s)| (p.as_str(), s.as_str())).collect();
        let dir = common::project("unique_boolean", &refs);
        build_and_run(&dir, b"LRT", &transform);

        // Only the separately built callback changes. The same client must
        // see the opposite result without losing or reordering either write.
        let path = dir.join(transform("fixture/provider.cinch"));
        let provider = fs::read_to_string(&path).unwrap();
        assert_eq!(provider.matches("17").count(), 1);
        fs::write(&path, provider.replace("17", "18")).unwrap();
        build_and_run(&dir, b"LRF", &transform);
        common::cleanup(&dir);
    }
}
