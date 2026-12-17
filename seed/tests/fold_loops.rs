//! Row-polymorphic stream folds with pure and effectful sources and consumers.
//! Use the selected frontend for execution and for code quality checks.
mod common;

use common::source_frontend::{run_project_source_io, run_project_with_ir};
use std::collections::{BTreeMap, BTreeSet};

fn source() -> &'static str {
    common::cinch_corpus::source("fold_loops", "row_polymorphic")
}

#[test]
fn callbacks_stop_and_preserve_order() {
    let (exit, output) = run_project_source_io(source(), b"", &[]).unwrap();
    assert_eq!(exit, 0);
    assert_eq!(output, "xyxxxyxx");
}

// Look only at workers reached by actual calls from main. The ABI may
// retain a generic definition and closure entry points for other callers.
fn symbol(line: &str) -> Option<&str> {
    Some(line.split_once('@')?.1.split_once('(')?.0.trim_matches('"'))
}

fn calls(body: &str) -> impl Iterator<Item = &str> {
    body.lines()
        .filter(|l| l.contains("call "))
        .filter_map(symbol)
}

// Compare calls, branches and comparisons on paths that can return to the loop header. On Halt
// the producer has already evaluated its strict next state and must drop
// it. Neither this exit nor unreachable cleanup blocks are loop costs.
fn loop_work(body: &str) -> Option<Vec<&str>> {
    let mut blocks = BTreeMap::<_, Vec<_>>::new();
    let mut block = "";
    for line in body.lines().map(str::trim) {
        if let Some(label) = line.strip_suffix(':') {
            block = label;
        } else {
            blocks.entry(block).or_default().push(line);
        }
    }
    let header = blocks
        .get("entry")?
        .iter()
        .find_map(|line| line.strip_prefix("br label %"))?;
    let mut live = BTreeSet::from([header]);
    loop {
        let before = live.len();
        for (&label, lines) in &blocks {
            if label != "entry"
                && lines
                    .iter()
                    .any(|line| targets(line).any(|t| live.contains(t)))
            {
                live.insert(label);
            }
        }
        if before == live.len() {
            break;
        }
    }
    if !blocks
        .get(header)?
        .iter()
        .any(|line| targets(line).any(|t| live.contains(t)))
    {
        return None;
    }
    let mut work = Vec::new();
    for label in live {
        for line in &blocks[label] {
            if line.starts_with("br ") {
                work.push("br");
            } else if line.contains(" = icmp ") {
                work.push("icmp");
            } else if line.contains("call ") {
                work.push(symbol(line).unwrap_or_else(|| panic!("indirect call in loop: {line}")));
            }
        }
    }
    work.sort_unstable();
    Some(work)
}

fn targets(line: &str) -> impl Iterator<Item = &str> {
    line.split("label %")
        .skip(1)
        .map(|s| s.split(',').next().unwrap())
}

#[test]
fn closed_callbacks_lower_to_direct_loops() {
    let (exit, output, ir) = run_project_with_ir(source()).unwrap();
    assert_eq!((exit, output.as_str()), (0, "xyxxxyxx"));
    check_loops(&ir, "fold-steps", &[0, 1], None);
}

fn definitions(ir: &str) -> BTreeMap<&str, &str> {
    ir.split("\ndefine ")
        .skip(1)
        .filter_map(|part| {
            let body = part.split_once("\n}")?.0;
            Some((symbol(body.lines().next()?)?, body))
        })
        .collect()
}

fn entry_calls<'a>(definitions: &BTreeMap<&'a str, &'a str>) -> BTreeSet<&'a str> {
    definitions
        .iter()
        .filter(|(name, _)| name.contains(".main"))
        .flat_map(|(_, body)| calls(body))
        .collect()
}

fn check_loops(ir: &str, driver: &str, expected_writes: &[usize], worker_arity: Option<usize>) {
    let plain = format!(".{driver}");
    let encoded = plain.replace('-', "$2d");
    let imported = encoded.replace('.', "$2e");
    let is_driver =
        |name: &str| name.contains(&plain) || name.contains(&encoded) || name.contains(&imported);
    let definitions = definitions(ir);
    let roots: BTreeSet<_> = entry_calls(&definitions)
        .into_iter()
        .filter(|name| is_driver(name))
        .collect();
    assert_eq!(
        roots.len(),
        expected_writes.len(),
        "expected specialized {driver} loops: {roots:?}"
    );
    if let Some(arity) = worker_arity {
        // Pass just the accumulator and the individual state fields.
        // Check the caller as well as the loop for residual dispatch.
        for root in &roots {
            let signature = definitions[root].lines().next().unwrap();
            let params = signature
                .split_once('(')
                .unwrap()
                .1
                .split_once(')')
                .unwrap()
                .0;
            assert_eq!(params.split(',').count(), arity, "{signature}");
        }
        for (_, body) in definitions
            .iter()
            .filter(|(name, body)| name.contains(".main") && calls(body).any(is_driver))
        {
            for name in calls(body) {
                assert!(
                    !name.contains("__apply")
                        && !name.contains("cinch.apply")
                        && !name.contains("TakeSt")
                        && !name.contains(".buffer")
                        && !name.contains(".Filling"),
                    "residual pipeline setup call {name}"
                );
            }
        }
    }
    // Allocations can also occur on exit paths (e.g. the final partial
    // batch). Check all of them separately from the cycle comparison.
    let mut manual_allocations = Vec::new();
    let mut worker_allocations = Vec::new();
    let mut manual = Vec::new();
    let mut seen = BTreeSet::new();
    let mut pending: Vec<_> = definitions
        .iter()
        .filter(|(name, _)| name.contains(".main"))
        .flat_map(|(_, body)| calls(body))
        .filter(|n| n.contains(".manual"))
        .collect();
    while let Some(name) = pending.pop() {
        if seen.insert(name) {
            let body = definitions[name];
            manual.extend(loop_work(body));
            manual_allocations.extend(calls(body).filter(|n| n.contains("cinch_alloc")));
            pending.extend(calls(body).filter(|n| n.contains(".manual")));
        }
    }
    assert_eq!(
        manual.len(),
        expected_writes.len(),
        "missing hand-written reference loops"
    );
    let mut folded = Vec::new();
    let mut effects = Vec::new();
    for root in roots {
        let mut seen = BTreeSet::new();
        let mut work = vec![root];
        let mut writes = 0;
        while let Some(name) = work.pop() {
            if !seen.insert(name) {
                continue;
            }
            let body = definitions[name];
            if let Some(work) = loop_work(body) {
                folded.push(work);
            }
            for callee in calls(body) {
                if is_driver(callee) {
                    work.push(callee);
                }
                if callee.contains("ioWrite") || callee.contains("cinch_io_write") {
                    writes += 1;
                }
                if callee.contains("cinch_alloc") {
                    assert!(
                        callee.starts_with("cinch_alloc_ctor_"),
                        "unexpected {callee}"
                    );
                    worker_allocations.push(callee);
                }
                for forbidden in [
                    "__apply",
                    "cinch.apply",
                    "evIsYielding",
                    "cinch_ev_",
                    "cinch_alloc_closure",
                    ".Position",
                    ".Again",
                    ".advance",
                    ".counter",
                    ".next-item",
                    ".bump",
                    ".keep",
                    ".add-item",
                    ".add$2ditem",
                    ".map-step",
                    ".filter-step",
                    ".take-step",
                    ".map$2dstep",
                    ".filter$2dstep",
                    ".take$2dstep",
                    ".next$2ditem",
                    ".visit",
                    ".buffered",
                    ".Flushed",
                    ".Filling",
                    ".pure-step",
                    ".pure$2dstep",
                    ".Yield",
                    ".More",
                    ".Halt",
                    ".evk",
                    "$evk",
                ] {
                    assert!(!callee.contains(forbidden), "residual {callee} in {name}");
                }
            }
        }
        effects.push(writes);
    }
    manual_allocations.sort();
    worker_allocations.sort();
    assert_eq!(
        worker_allocations, manual_allocations,
        "different allocations"
    );
    manual.sort();
    folded.sort();
    assert_eq!(folded, manual, "different work inside the loop");
    effects.sort();
    assert_eq!(effects, expected_writes, "unexpected IO call sites");
}

#[test]
fn yielding_callback_keeps_its_handler_and_skips() {
    let source = common::cinch_corpus::source("fold_loops", "yielding");
    let (exit, output, ir) = run_project_with_ir(source).unwrap();
    assert_eq!((exit, output.as_str()), (0, ""));
    // The staged entry must resolve both direct callbacks even when they
    // can suspend. Handler continuations are still expected in this case.
    if std::env::var_os("CINCH_TEST_STANDALONE").is_some()
        && common::external_frontend::configured().unwrap().is_some()
    {
        let definitions = definitions(&ir);
        let roots = entry_calls(&definitions);
        for driver in ["fold$2dsteps", "fold$2dpull"] {
            let direct = roots
                .iter()
                .filter(|name| name.contains(driver))
                .any(|name| {
                    definitions.get(name).is_some_and(|body| {
                        !calls(body).any(|c| c.contains("__apply") || c.contains("cinch.apply"))
                    })
                });
            assert!(
                direct,
                "missing direct throwing callback worker for {driver}"
            );
        }
    }
}

#[test]
fn effectful_pull_preserves_order_and_stops_without_reading_ahead() {
    let source = common::cinch_corpus::source("fold_loops", "effectful_pull");
    let (exit, output, ir) = run_project_with_ir(source).unwrap();
    assert_eq!(exit, 0);
    // Each read prints r. The fifth item halts before the consumer writes.
    assert_eq!(output, "rxryrxrxr".repeat(2));
    check_loops(&ir, "fold-pull", &[2], None);
}

#[test]
fn one_consumer_runs_on_producers_lists_and_effectful_pulls() {
    let source = common::cinch_corpus::source("fold_loops", "shared");
    let (exit, output) = run_project_source_io(source, b"", &[]).unwrap();
    assert_eq!(exit, 0);
    // Two visits per source. Skip, Halt and Done pull without visiting
    // the consumer's writing branch. The empty list has no effects.
    assert_eq!(output, concat!("xx", "xx", "rrxrxr", "r"));
}

#[test]
fn pipeline() {
    let source = common::cinch_corpus::source("fold_loops", "pipeline");
    let (exit, output, ir) = run_project_with_ir(source).unwrap();
    assert_eq!(exit, 0, "{output}");
    check_loops(&ir, "fold-pull", &[0], Some(3));
}

#[test]
fn pipeline_io() {
    let source = common::cinch_corpus::source("fold_loops", "pipeline_io");
    let (exit, output, ir) = run_project_with_ir(source).unwrap();
    assert_eq!(exit, 0, "{output}");
    assert_eq!(output, "rmfcrmfcrmfrmfc".repeat(2));
    check_loops(&ir, "fold-pull", &[4], Some(3));
}

#[test]
fn pipeline_order() {
    let source = common::cinch_corpus::source("fold_loops", "pipeline_order");
    let (exit, output) = run_project_source_io(source, b"", &[]).unwrap();
    assert_eq!(exit, 0, "{output}");
    // Zero reads nothing. Taking two before filtering stops at the
    // rejection, while taking two afterwards needs one more accepted item.
    assert_eq!(output, concat!("rfcrrf", "rfcrrfrfc", "rfcrfc", "r"));
}

#[test]
fn pipeline_mixed() {
    let source = common::cinch_corpus::source("fold_loops", "pipeline_mixed");
    let (exit, output, ir) = run_project_with_ir(source).unwrap();
    assert_eq!((exit, output.as_str()), (0, "cccc"));
    check_loops(&ir, "fold-steps", &[1], Some(3));
}

#[test]
fn buffered() {
    let source = common::cinch_corpus::source("fold_loops", "buffered");
    let (exit, output, ir) = run_project_with_ir(source).unwrap();
    assert_eq!((exit, output.as_str()), (0, "rrrwrrrwrrwrrrwrrrwrrw"));
    check_loops(&ir, "fold-pull", &[3], Some(5));
}

#[test]
fn buffered_pure() {
    let source = common::cinch_corpus::source("fold_loops", "buffered_pure");
    let (exit, output, ir) = run_project_with_ir(source).unwrap();
    assert_eq!((exit, output.as_str()), (0, ""));
    check_loops(&ir, "fold-steps", &[0], Some(5));
}

#[test]
fn buffered_edges() {
    let source = common::cinch_corpus::source("fold_loops", "buffered_edges");
    let (exit, output) = run_project_source_io(source, b"", &[]).unwrap();
    assert_eq!(exit, 0);
    // Width zero, empty source, singletons, exact multiple with Skip,
    // Halt on a full batch, Halt on EOF flush, upstream take with Skip.
    assert_eq!(
        output,
        concat!("", "r", "rwrwr", "rrrwrrwr", "rrrh", "rrrh", "rrrw")
    );
}

#[test]
fn buffered_throw() {
    let source = common::cinch_corpus::source("fold_loops", "buffered_throw");
    let (exit, output) = run_project_source_io(source, b"", &[]).unwrap();
    assert_eq!((exit, output.as_str()), (0, ""));
}

#[test]
fn user_defined_binary_transition_with_three_state_fields() {
    let source = common::cinch_corpus::source("fold_loops", "walk");
    let (exit, output, ir) = run_project_with_ir(source).unwrap();
    assert_eq!((exit, output.as_str()), (0, "xxxxxx"));
    check_loops(&ir, "walk-events", &[1], Some(4));
}

#[test]
fn separate_user_defined_driver_specializes_in_its_caller() {
    let (exit, output, ir) = common::source_frontend::run_project_files_with_ir(&[
        (
            "Main.cinch",
            common::cinch_corpus::source("fold_loops", "listener"),
        ),
        (
            "fixture/events.cinch",
            common::cinch_corpus::source("fold_loops", "events"),
        ),
    ])
    .unwrap();
    assert_eq!((exit, output.as_str()), (0, "xxxxxx"));
    check_loops(&ir, "walk-events", &[1], Some(4));
}

#[test]
fn callbacks_exchanged_on_the_back_edge_are_not_constants() {
    let source = common::cinch_corpus::source("fold_loops", "changing");
    let (exit, output) = run_project_source_io(source, b"", &[]).unwrap();
    assert_eq!((exit, output.as_str()), (0, ""));
}

#[test]
fn monomorphic_loop_needs_no_evidence_or_state_wrapper() {
    let source = common::cinch_corpus::source("fold_loops", "plain");
    let (exit, output, ir) = run_project_with_ir(source).unwrap();
    assert_eq!((exit, output.as_str()), (0, ""));
    check_loops(&ir, "count-down", &[0], Some(2));
}

#[test]
fn simulation_rules_preserve_the_observed_step() {
    let source = common::cinch_corpus::source("fold_loops", "simulation");
    let (exit, output) = run_project_source_io(source, b"", &[]).unwrap();
    assert_eq!((exit, output.as_str()), (0, ""));
}

#[test]
fn swapping_events_is_not_a_valid_simulation() {
    let source = common::cinch_corpus::source("fold_loops", "wrong_order");
    let error = common::source_frontend::check_sources(source, "Main.cinch").unwrap_err();
    assert!(error.contains("grind"), "{error}");
}
