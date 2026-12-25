//! CT-212. Check the effect trace with either frontend and the selected
//! runner in the Stage 3 IR retained by the same executable build.
mod common;

use common::cinch_corpus::source;
use common::source_frontend::run_project_build;
use std::fs;

fn program(case: &str) -> String {
    let fixture = |name| source("stream_bundles", name);
    let mut text = fixture("fold").to_owned();
    if case == "reordered" {
        text = text
            .replace("Bundle", "Routes")
            .replace("scalar", "singletons")
            .replace("pairs", "batched");
    } else {
        text.push('\n');
        text.push_str(fixture("dispatch"));
    }
    text.push('\n');
    text.push_str(fixture(case));
    text
}

fn execute(case: &str, input: &[u8], expected: &str) -> Option<String> {
    let text = if case == "steps" {
        source("stream_bundles", case).to_owned()
    } else {
        program(case)
    };
    let (exit, trace, ir) = run_project_build(
        &[("Main.cinch", &text)],
        input,
        &[],
        false,
        |exe| {
            if common::external_frontend::configured()?.is_some() {
                fs::read_to_string(exe.with_extension("ll"))
                    .map(Some)
                    .map_err(|error| error.to_string())
            } else {
                Ok(None)
            }
        },
    )
    .unwrap();
    assert_eq!(exit, 0, "{case}: {trace}");
    assert_eq!(trace, expected, "{case}");
    ir
}

fn entry(ir: &str) -> &str {
    ir.split("\ndefine ")
        .skip(1)
        .find(|body| body.lines().next().unwrap().contains("@\"cinch.typed.main.lambda1\"("))
        .and_then(|body| body.split_once("\n}"))
        .expect("missing IO entry")
        .0
}

fn direct_calls(ir: &str, expected: &[&str]) {
    let body = entry(ir);
    assert!(!body.contains("@__apply"), "{body}");
    let calls: Vec<_> = body
        .lines()
        .filter(|line| line.contains("call "))
        .filter_map(|line| line.split_once("@\"cinch.typed.m.Main."))
        .map(|(_, call)| {
            // Callback and selector disappear. Only accumulator and state
            // remain on the selected edge, regardless of worker numbering.
            let (symbol, args) = call.split_once("\"(").unwrap();
            assert!(args.starts_with("i64 0, i64 5)"), "{body}");
            symbol.split('$').next().unwrap()
        })
        .collect();
    assert_eq!(calls, expected, "{body}");
}

#[test]
fn known_demand_enters_only_the_selected_runner() {
    if let Some(ir) = execute("known", b"", "prvrvprv") {
        direct_calls(&ir, &["pairs"]);
    }
}

#[test]
fn reordered_entries_and_arms_follow_their_bindings() {
    if let Some(ir) = execute("reordered", b"", "srvsrvsrvprvrvprv") {
        direct_calls(&ir, &["singletons", "batched"]);
    }
}

#[test]
fn runtime_demand_keeps_both_choices() {
    for (input, trace) in [(b"s", "srvsrvsrv"), (b"g", "prvrvprv")] {
        if let Some(ir) = execute("opaque", input, trace) {
            let body = entry(&ir);
            assert!(body.lines().any(|line| {
                line.contains("call ") && line.contains(".Main.consume") && line.contains("\"(i64 %")
            }), "expected a dynamic selector in {body}");
        }
    }
}

#[test]
fn unused_effectful_entry_is_evaluated_once_in_order() {
    let _ = execute("strict", b"", "abprvrvprv");
}

#[test]
fn step_fields_are_strict_and_guard_failure_resumes_matching() {
    if let Some(ir) = execute("steps", b"", "rrrrrppm") {
        let body = ir.split("\ndefine ").find(|def| {
            def.lines().next().unwrap_or("").contains(".Main.read\"(")
        }).unwrap().split("\n}").next().unwrap();
        assert!(!body.contains(".Main.next\"("), "{body}");
        assert!(!body.contains("alloc."), "{body}");
    }
}
