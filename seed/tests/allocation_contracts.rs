//! Path-sensitive no-allocation checks for the generated success loop.
#[path = "common/allocation_contract.rs"]
mod allocation_contract;
mod common;
#[path = "common/inspection.rs"]
mod inspection;

use allocation_contract::no_alloc_on_success;
use common::cinch_corpus::source;
use inspection::{Graph, Kind};
use std::time::Instant;

const SUITE: &str = "allocation_contracts";

// The fixture's third argument selects the error arm. Identify the true
// successor independently of any allocation, constructor or block name.
// If this ABI or branch shape changes, require a fresh selection.
fn failure_exit<'a>(graph: &'a Graph, root: &str) -> &'a str {
    let blocks = graph.blocks(root).unwrap();
    let mut exits = blocks.iter().filter_map(|(_, lines, successors)| {
        let condition = lines
            .iter()
            .find_map(|line| line.strip_suffix(" = icmp ne i64 %arg2, 0"))?;
        let branch = lines.last()?;
        (successors.len() == 2 && branch.starts_with(&format!("br i1 {condition},")))
            .then(|| successors[0].as_str())
    });
    let exit = exits.next().expect("expected the error flag branch");
    assert!(exits.next().is_none(), "ambiguous error branch");
    assert_eq!(
        blocks
            .iter()
            .flat_map(|b| b.2)
            .filter(|s| *s == exit)
            .count(),
        1
    );
    exit
}

#[test]
fn distinguishes_error_allocation_from_an_imported_success_cost() {
    for case in ["steps", "wrong", "hidden"] {
        for renamed in [false, true] {
            let rename = |s: &str| {
                if renamed {
                    s.replace("drive", "walk")
                        .replace("advance", "toggle")
                        .replace("history", "journal")
                        .replace("Outcome", "Answer")
                        .replace("Failed", "Rejected")
                } else {
                    s.to_owned()
                }
            };
            let client = rename(source(SUITE, "loop"));
            let provider = rename(source(SUITE, case));
            let files = [
                ("Main.cinch", client.as_str()),
                ("fixture/steps.cinch", provider.as_str()),
            ];
            let (exit, output, graph) = inspection::run(&files).unwrap();
            assert!(output.is_empty());
            assert_eq!(exit, if case == "wrong" { 2 } else { 0 }, "{case}");
            if common::external_frontend::configured().unwrap().is_none() {
                continue;
            }

            let suffix = if renamed { ".walk#tail" } else { ".drive#tail" };
            let mut workers = graph.names().filter(|name| name.ends_with(suffix));
            let root = workers.next().expect("missing residual worker");
            assert!(workers.next().is_none());
            let error = failure_exit(&graph, root);
            assert!(
                graph
                    .inspect(root)
                    .unwrap()
                    .iter()
                    .any(|finding| finding.block == error
                        && finding.kind == Kind::Allocation
                        && finding.path.len() == 1),
                "missing allocating error arm"
            );

            let start = Instant::now();
            let result = no_alloc_on_success(&graph, root, &[error]);
            eprintln!("{case} {root} inspection {:?}", start.elapsed());
            if case == "hidden" {
                let reason = result.unwrap_err();
                let target = if renamed { "journal" } else { "history" };
                let adapter = if renamed { "toggle" } else { "advance" };
                assert!(
                    reason
                        .lines()
                        .any(|line| line.starts_with("Allocation via ")
                            && line.contains(root)
                            && line.contains(adapter)
                            && line.contains(target)),
                    "{reason}"
                );
                eprintln!("{reason}");
            } else {
                result.unwrap();
            }
        }
    }
}

#[test]
fn exceptions_do_not_mask_shared_or_unverified_work() {
    let graph = Graph::parse(include_str!("fixtures/allocation_contracts.ll")).unwrap();
    no_alloc_on_success(&graph, "separate", &["bad"]).unwrap();
    no_alloc_on_success(&graph, "several", &["bad", "other"]).unwrap();
    for root in [
        "shared",
        "cycled",
        "unknown",
        "reentrant",
        "several",
        "both",
    ] {
        let reason = no_alloc_on_success(&graph, root, &["bad"]).unwrap_err();
        let needle = match root {
            "unknown" => "External",
            "reentrant" => "reentrant",
            _ => "Allocation",
        };
        assert!(reason.contains(needle), "{reason}");
    }
    for exits in [&["start"][..], &["missing"], &["dead"], &["bad", "ok"]] {
        assert!(no_alloc_on_success(&graph, "separate", exits).is_err());
    }
}
