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
fn cycle_lines(body: &str) -> Option<Vec<&str>> {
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
    Some(
        live.into_iter()
            .flat_map(|label| blocks[label].iter().copied())
            .collect(),
    )
}

fn cycle_calls<'a>(lines: &[&'a str]) -> Vec<&'a str> {
    lines
        .iter()
        .filter(|line| line.contains("call "))
        .map(|line| symbol(line).unwrap_or_else(|| panic!("indirect call in loop: {line}")))
        .collect()
}

fn loop_work(body: &str) -> Option<Vec<&str>> {
    let lines = cycle_lines(body)?;
    let mut work = cycle_calls(&lines);
    for line in lines {
        if line.starts_with("br ") {
            work.push("br");
        } else if line.contains(" = icmp ") {
            work.push("icmp");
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

// Once a callback is inlined, its operation dispatch lives in the driver.
// Account for each curried handler application by following its SSA
// callee back to a vtable load. An ordinary callback is still forbidden.
fn direct_callbacks(body: &str) -> bool {
    let mut handler_values = BTreeSet::new();
    for line in body.lines().map(str::trim).filter(|l| l.contains("call ")) {
        let Some(name) = symbol(line) else {
            return false;
        };
        if name.contains("__apply") || name.contains("cinch.apply") {
            let callee = line
                .split_once('(')
                .and_then(|(_, args)| args.split(',').next())
                .and_then(|arg| arg.split_whitespace().last());
            if !callee.is_some_and(|v| handler_values.contains(v)) {
                return false;
            }
        } else if name != "cinch_ev_vtable_slot" {
            continue;
        }
        if let Some((result, _)) = line.split_once(" = ") {
            handler_values.insert(result);
        }
    }
    true
}

#[test]
fn handler_dispatch_does_not_mask_indirect_callbacks() {
    let dispatch = "%h = call i64 @cinch_ev_vtable_slot(ptr %e, i64 1)\n\
                    %partial = call i64 @__apply(i64 %h, i64 1, ptr %a)\n\
                    %r = call i64 @__apply(i64 %partial, i64 1, ptr %b)";
    assert!(direct_callbacks(dispatch));
    assert!(!direct_callbacks(&format!(
        "{dispatch}\n%v = call i64 @__apply(i64 %arg0, i64 1, ptr %a)"
    )));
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
                    definitions
                        .get(name)
                        .is_some_and(|body| direct_callbacks(body))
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

fn driver_cycle<'a>(ir: &'a str, driver: &str) -> Vec<&'a str> {
    let defs = definitions(ir);
    let entry = entry_calls(&defs);
    entry
        .iter()
        .filter(|n| n.contains(driver))
        .find_map(|name| {
            let body = defs.get(name)?;
            cycle_lines(body).or_else(|| {
                calls(body)
                    .filter(|n| n.contains(driver))
                    .find_map(|n| cycle_lines(defs.get(n)?))
            })
        })
        .unwrap_or_else(|| panic!("no reachable back edge for {driver}"))
}

#[test]
fn boxed_accumulator_survives_loop_releases() {
    let source = common::cinch_corpus::source("fold_loops", "boxed");
    let (exit, output, ir) = run_project_with_ir(source).unwrap();
    assert_eq!((exit, output.as_str()), (0, ""));
    check_direct_comparisons(&ir, &["fold$2dpull"], &[("ugt", 9223372036854775805, 1)]);
}

#[test]
fn pipeline() {
    let source = common::cinch_corpus::source("fold_loops", "pipeline");
    let (exit, output, ir) = run_project_with_ir(source).unwrap();
    assert_eq!(exit, 0, "{output}");
    check_loops(&ir, "fold-pull", &[0], Some(3));
    check_direct_comparisons(
        &ir,
        &["fold$2dpull", ".manual"],
        &[("eq", 0, 2), ("ne", 6, 1)],
    );
}

// Parity alone would let both loops regress to dictionary calls.
// An immediate Nat literal is distinguishable even from a boxed operand.
fn check_direct_comparisons(ir: &str, drivers: &[&str], expected: &[(&str, u64, usize)]) {
    if std::env::var_os("CINCH_TEST_STANDALONE").is_none()
        || common::external_frontend::configured().unwrap().is_none()
    {
        return;
    }
    require_direct_comparisons(ir, drivers, expected);
}

fn require_direct_comparisons(ir: &str, drivers: &[&str], expected: &[(&str, u64, usize)]) {
    for &driver in drivers {
        let cycle = driver_cycle(ir, driver);
        for &(predicate, literal, count) in expected {
            let pattern = format!(" = icmp {predicate} i64 ");
            let tagged = (literal * 2 + 1).to_string();
            let matches = cycle
                .iter()
                .filter_map(|line| line.split_once(&pattern))
                .filter(|(_, operands)| operands.split(", ").any(|v| v == tagged))
                .count();
            assert_eq!(matches, count, "{driver}: {cycle:?}");
        }
        for line in cycle_calls(&cycle) {
            for forbidden in ["instance-method", "cinch_nat_cmp", "cinch_int_cmp", "apply"] {
                assert!(!line.contains(forbidden), "{driver}: {line}");
            }
        }
    }
}

#[test]
fn pipeline_io() {
    let source = common::cinch_corpus::source("fold_loops", "pipeline_io");
    let (exit, output, ir) = run_project_with_ir(source).unwrap();
    assert_eq!(exit, 0, "{output}");
    assert_eq!(output, "rmfcrmfcrmfrmfc".repeat(2));
    check_loops(&ir, "fold-pull", &[4], Some(3));
    check_direct_comparisons(
        &ir,
        &["fold$2dpull", ".manual"],
        &[("eq", 0, 2), ("ne", 6, 1)],
    );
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

// A handler may still allocate a continuation or abort on the exit path.
// Only inspect blocks that can branch back to a reachable loop header.
fn check_operation_cycles(ir: &str, drivers: &[&str]) {
    if std::env::var_os("CINCH_TEST_STANDALONE").is_none()
        || common::external_frontend::configured().unwrap().is_none()
    {
        return;
    }
    for &driver in drivers {
        let cycle = cycle_calls(&driver_cycle(ir, driver));
        for op in &cycle {
            for forbidden in ["cinch_ev_", ".checked", ".visit", "alloc", "apply", driver] {
                assert!(!op.contains(forbidden), "{driver}: {cycle:?}");
            }
        }
    }
}

#[test]
fn operation_exit_leaves_the_success_cycle_free_of_handler_work() {
    let source = common::cinch_corpus::source("fold_loops", "operation_exit");
    let (exit, output, ir) = run_project_with_ir(source).unwrap();
    assert_eq!((exit, output.as_str()), (0, ""));
    check_operation_cycles(&ir, &["fold$2dpull", ".manual"]);
    check_direct_comparisons(
        &ir,
        &["fold$2dpull", ".manual"],
        &[("eq", 0, 1), ("eq", 3, 1)],
    );
}

#[test]
fn operation_resume_can_choose_either_consumer_arm() {
    let source = common::cinch_corpus::source("fold_loops", "operation_resume");
    let (exit, output, ir) = run_project_with_ir(source).unwrap();
    assert_eq!((exit, output.as_str()), (0, ""));
    check_operation_cycles(&ir, &["fold$2dsteps"]);
}

#[test]
fn operation_argument_retains_the_recursive_continuation() {
    let source = common::cinch_corpus::source("fold_loops", "operation_argument");
    let (exit, output, _) = run_project_with_ir(source).unwrap();
    assert_eq!((exit, output.as_str()), (0, ""));
}

#[test]
fn operation_exit_releases_the_old_accumulator_and_transfers_the_error() {
    let source = common::cinch_corpus::source("fold_loops", "operation_owned");
    let (exit, output, ir) = run_project_with_ir(source).unwrap();
    assert_eq!((exit, output.as_str()), (0, ""));
    check_operation_cycles(&ir, &["fold$2dsteps"]);
}

#[test]
fn foldable_stops_at_the_decisive_element_across_storage_boundaries() {
    let source = common::cinch_corpus::source("fold_loops", "containers");
    let (exit, output) = run_project_source_io(source, b"", &[]).unwrap();
    assert_eq!(exit, 0, "{output}");
    // Observe every visit, even a discarded result after Halt.
    assert_eq!(output, "x".repeat(2 + 1 + 2 + 2 + 66 + 1 + 97 + 2));
}

#[test]
fn foldable_method_matches_the_handwritten_list_loop() {
    let (exit, output, ir) = common::source_frontend::run_project_ir_at_scope(&[
        ("Main.cinch", common::cinch_corpus::source("fold_loops", "listcost")),
        ("fixture/numbers.cinch", common::cinch_corpus::source("fold_loops", "numbers")),
    ], true).unwrap();
    assert_eq!((exit, output.as_str()), (0, "xxxx"));
    check_loops(&ir, "list-until", &[1], Some(2));
    let driver = if ir.contains("list$2duntil") { "list$2duntil" } else { "list-until" };
    require_direct_comparisons(&ir, &[driver, ".manual"], &[("eq", 2, 1)]);
}

#[test]
fn method_delegates_preserve_parameter_identity_and_order() {
    let source = common::cinch_corpus::source("fold_loops", "delegates");
    let (exit, output, _) = common::source_frontend::run_project_ir_at_scope(&[
        ("Main.cinch", source),
        ("fixture/choose.cinch", common::cinch_corpus::source("fold_loops", "choose")),
    ], true).unwrap();
    assert_eq!((exit, output.as_str()), (0, "aba"));
}
