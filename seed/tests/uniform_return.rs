//! CT-201. A constant result does not make an effectful callback removable.
mod common;
#[path = "common/inspection.rs"]
#[allow(dead_code)]
mod inspection;

use common::cinch_corpus::{project_files, source};
use inspection::Graph;
use std::{fs, path::Path, process::Command};

fn build_and_run(dir: &Path, expected: &[u8], consumer: &str) {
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

    if common::external_frontend::configured().unwrap().is_none() {
        return;
    }
    // Parse only the client so calls to the separately built observer are
    // external edges. Check their actual arguments before LLVM optimizes.
    let graph = Graph::parse(&fs::read_to_string(exe.with_extension("ll")).unwrap()).unwrap();
    // Specialization can remove or clone the caller. Identify each
    // consumer by its stable external edge and check every surviving copy.
    let mut calls = Vec::new();
    for root in graph.names() {
        calls.extend(graph.inspect_where(root, |name, _| name == root).unwrap());
    }
    for (suffix, constant) in [
        ("", true),
        ("captured", true),
        ("mixed", false),
        ("unknown", false),
    ] {
        let target = format!("{consumer}{suffix}");
        let mut reports = calls.iter().filter(|f| f.target == target).peekable();
        assert!(reports.peek().is_some(), "missing call to {target}");
        for call in reports {
            // Cinch represents a small Nat as (n << 1) | 1.
            let expected_arg = if constant { "(i64 15)" } else { "(i64 %" };
            assert!(call.line.contains(expected_arg), "{target}: {}", call.line);
        }
    }
}

#[test]
fn keep_effects_and_propagate_only_exhaustive_agreement() {
    for rename in [false, true] {
        let transform = |text: &str| {
            if rename {
                text.replace("bridge", "relay")
                    .replace("through", "invoke")
                    .replace("remote", "supplied")
                    .replace("report", "observe")
                    .replace("emit-", "write-")
            } else {
                text.to_owned()
            }
        };
        let files = project_files("uniform_return", source("uniform_return", "client"));
        let inputs: Vec<_> = files
            .iter()
            .map(|(p, s)| (transform(p), transform(s)))
            .collect();
        let refs: Vec<_> = inputs.iter().map(|(p, s)| (p.as_str(), s.as_str())).collect();
        let dir = common::project("uniform_return", &refs);
        let consumer = transform("fixture/bridge.report");
        build_and_run(&dir, b"A7B7A7C7C8A7L77L7M77N7R77S7D7", &consumer);

        // A provider body edit with an unchanged API must not leave the
        // earlier return value baked into the client or its cached object.
        let path = dir.join(transform("fixture/bridge.cinch"));
        let provider = fs::read_to_string(&path).unwrap();
        assert_eq!(provider.matches('7').count(), 1);
        fs::write(&path, provider.replace('7', "8")).unwrap();
        build_and_run(&dir, b"A7B7A7C7C8A7L77L7M77N7R77S7D8", &consumer);
        common::cleanup(&dir);
    }
}
