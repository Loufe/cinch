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
    let raw = line.split_once('@')?.1.split_once('(')?.0.trim_matches('"');
    Some(if raw.starts_with("__apply.") { "__apply" } else { raw })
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
    cycle_paths(body, false)
}

fn cycle_paths(body: &str, before_operation: bool) -> Option<Vec<&str>> {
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
    if before_operation {
        // A resumable handler can itself return More. Inspect all normal
        // paths to the back edge, stopping at the first operation lookup.
        let mut pending = vec![header];
        let mut seen = BTreeSet::new();
        while let Some(label) = pending.pop() {
            if !seen.insert(label) {
                continue;
            }
            let lines = blocks.get_mut(label)?;
            if lines
                .iter()
                .any(|line| matches!(symbol(line), Some("cinch.runtime.evLookup" | "cinch_ev_lookup")))
            {
                lines.clear();
            } else {
                pending.extend(lines.iter().flat_map(|line| targets(line)));
            }
        }
        blocks.retain(|label, _| seen.contains(label));
    }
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
        .map(|s| s.split([',', ' ']).next().unwrap())
}

#[test]
fn closed_callbacks_lower_to_direct_loops() {
    let (exit, output, ir) = run_project_with_ir(source()).unwrap();
    assert_eq!((exit, output.as_str()), (0, "xyxxxyxx"));
    check_loops(&ir, "steps", &[0, 1], None);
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

// Native typed IR wraps the allocator in a size-specific helper. Count
// calls to that helper even when they occur only on the finish path.
fn allocation(name: &str) -> bool {
    name.starts_with("cinch_alloc") || name.starts_with("cinch.typed.alloc.")
}

fn check_loops(ir: &str, driver: &str, expected_writes: &[usize], worker_arity: Option<usize>) {
    check_against_manual(ir, driver, expected_writes, worker_arity, 1)
}

fn check_against_manual(
    ir: &str,
    driver: &str,
    expected_writes: &[usize],
    worker_arity: Option<usize>,
    variants: usize,
) {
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
            manual_allocations.extend(calls(body).filter(|n| allocation(n)));
            pending.extend(calls(body).filter(|n| n.contains(".manual")));
        }
    }
    assert_eq!(
        manual.len() * variants,
        expected_writes.len(),
        "missing hand-written reference loops"
    );
    if variants > 1 {
        assert_eq!(manual.len(), 1);
        assert!(manual_allocations.is_empty());
        manual.resize(variants, manual[0].clone());
    }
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
                if allocation(callee) {
                    assert!(
                        callee.starts_with("cinch_alloc_ctor_")
                            || callee.starts_with("cinch.typed.alloc.ctor."),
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
    let mut handler_ptrs = BTreeSet::new();
    let mut slots = BTreeSet::new();
    for line in body.lines().map(str::trim) {
        // The seed spills the vtable entry to a local slot. Trace only
        // straight-line reloads and invalidate a slot on every overwrite.
        if line.ends_with(':') {
            slots.clear();
        }
        if let Some((value, slot)) = line
            .strip_prefix("store i64 ")
            .and_then(|l| l.split_once(", ptr "))
        {
            slots.remove(slot);
            if handler_values.contains(value) {
                slots.insert(slot);
            }
        }
        if let Some((result, slot)) = line.split_once(" = load i64, ptr ") {
            if slots.contains(slot) {
                handler_values.insert(result);
            }
        }
        // The seed can tail-call the second application of a handler.
        // Its first argument is the closure pointer from the vtable path.
        if let Some((ptr, cast)) = line.split_once(" = inttoptr i64 ") {
            if cast.strip_suffix(" to ptr").is_some_and(|v| handler_values.contains(v)) {
                handler_ptrs.insert(ptr);
            }
        }
        if let Some((_, call)) = line.split_once(" = musttail call tailcc i64 %") {
            let closure = call.split_once("(ptr ").and_then(|(_, args)| args.split(',').next());
            if closure.is_some_and(|ptr| handler_ptrs.contains(ptr)) {
                continue;
            }
        }
        if !line.contains("call ") {
            continue;
        }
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
        } else if !matches!(name, "cinch_ev_vtable_slot" | "cinch.runtime.evVtableSlot") {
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
    let tail = "%closure = inttoptr i64 %partial to ptr\n\
                %v = musttail call tailcc i64 %entry(ptr %closure, i64 1)";
    assert!(direct_callbacks(&format!("{dispatch}\n{tail}")));
    assert!(!direct_callbacks(&format!(
        "{dispatch}\n{}", tail.replace("%partial", "%arg0")
    )));
    let spill = "%h = call i64 @cinch_ev_vtable_slot(ptr %e, i64 1)\nstore i64 %h, ptr %s";
    let reload = "%f = load i64, ptr %s\n%r = call i64 @__apply(i64 %f, i64 2, ptr %a)";
    assert!(direct_callbacks(&format!("{spill}\n{reload}")));
    assert!(!direct_callbacks(&format!(
        "{spill}\nstore i64 %other, ptr %s\n{reload}"
    )));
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
                .filter(|name| matches_driver(name, driver))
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
    check_loops(&ir, "pull", &[2], None);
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

// The seed spells these drivers fold-pull and fold-steps. A separately
// compiled stream/fold qualifies the member with its encoded module path.
// Match both at the entry and on the way through any worker or tail stub.
fn matches_driver(name: &str, driver: &str) -> bool {
    match driver {
        "fold$2dpull" => ["fold-pull", "fold$2dpull", "stream$2ffold$2epull"],
        "fold$2dsteps" => ["fold-steps", "fold$2dsteps", "stream$2ffold$2esteps"],
        _ => return name.contains(driver),
    }
    .iter()
    .any(|stem| {
        name.match_indices(*stem).any(|(start, _)| {
            let suffix = &name[start + stem.len()..];
            suffix.is_empty() || suffix.starts_with(['$', '#', '.'])
        })
    })
}

#[test]
fn fold_driver_names_distinguish_qualified_workers_from_callbacks() {
    for name in [
        "cinch.fold-pull",
        "cinch.typed.m.Main.fold$2dpull$worker1",
        "cinch.typed.i.stream$2ffold$2epull$pe0$pe1$pe2#loop",
    ] {
        assert!(matches_driver(name, "fold$2dpull"), "{name}");
        assert!(!matches_driver(name, "fold$2dsteps"), "{name}");
    }
    let steps = "cinch.typed.i.stream$2ffold$2esteps$pe0$pe1$pe2#loop";
    assert!(matches_driver(steps, "fold$2dsteps"));
    assert!(!matches_driver(steps, "fold$2dpull"));
    for name in [
        "cinch.typed.m.Main.pull",
        "cinch.typed.i.other$2ffold$2epull",
        "cinch.typed.i.stream$2ffold$2epuller",
    ] {
        assert!(!matches_driver(name, "fold$2dpull"), "{name}");
    }
}

fn driver_cycle<'a>(ir: &'a str, driver: &str) -> Vec<&'a str> {
    cycle_lines(driver_body(ir, driver)).unwrap()
}

fn driver_body<'a>(ir: &'a str, driver: &str) -> &'a str {
    let defs = definitions(ir);
    let mut pending: Vec<_> = entry_calls(&defs)
        .into_iter()
        .filter(|n| matches_driver(n, driver))
        .collect();
    let mut seen = BTreeSet::new();
    while let Some(name) = pending.pop() {
        if !seen.insert(name) {
            continue;
        }
        let Some(body) = defs.get(name) else { continue };
        if cycle_lines(body).is_some() {
            return body;
        }
        pending.extend(calls(body).filter(|n| matches_driver(n, driver)));
    }
    panic!("no reachable back edge for {driver}")
}

// Keep the default opaque-module execution and compare it with the
// separately compiled build whose dependency keys include checked bodies.
// The staged frontend already produces the latter under --release.
fn run_specialized(source: &str) -> Result<(i32, String, String), String> {
    let result = run_project_with_ir(source)?;
    if common::external_frontend::configured()?.is_some() {
        return Ok(result);
    }
    let specialized =
        common::source_frontend::run_project_ir_at_scope(&[("Main.cinch", source)], true)?;
    assert_eq!((result.0, result.1), (specialized.0, specialized.1.clone()));
    Ok(specialized)
}

#[test]
fn boxed_accumulator_survives_loop_releases() {
    let source = common::cinch_corpus::source("fold_loops", "boxed");
    let (exit, output, ir) = run_specialized(source).unwrap();
    assert_eq!((exit, output.as_str()), (0, ""));
    require_direct_comparisons(&ir, &["fold$2dpull"], &[("ugt", 9223372036854775805, 1)]);
}

#[test]
fn pipeline() {
    let source = common::cinch_corpus::source("fold_loops", "pipeline");
    let (exit, output, ir) = run_specialized(source).unwrap();
    assert_eq!(exit, 0, "{output}");
    check_loops(&ir, "pull", &[0], Some(3));
    require_direct_comparisons(
        &ir,
        &["fold$2dpull", ".manual"],
        &[("eq", 0, 2), ("ne", 6, 1)],
    );
}

// Parity alone would let both loops regress to dictionary calls.
// An immediate Nat literal is distinguishable even from a boxed operand.
fn require_direct_comparisons(ir: &str, drivers: &[&str], expected: &[(&str, u64, usize)]) {
    for &driver in drivers {
        let cycle = driver_cycle(ir, driver);
        require_cycle_comparisons(driver, &cycle, expected);
    }
}

fn require_cycle_comparisons(driver: &str, cycle: &[&str], expected: &[(&str, u64, usize)]) {
    for &(predicate, literal, count) in expected {
        let pattern = format!(" = icmp {predicate} i64 ");
        let tagged = literal * 2 + 1;
        let matches = cycle
            .iter()
            .filter_map(|line| line.split_once(&pattern))
            .filter(|(_, operands)| {
                operands.split(", ").any(|v| {
                    // LLVM accepts either decimal spelling of the same i64.
                    v.parse::<u64>().ok() == Some(tagged)
                        || v.parse::<i64>().ok().map(|n| n as u64) == Some(tagged)
                })
            })
            .count();
        assert_eq!(matches, count, "{driver}: {cycle:?}");
    }
    for line in cycle_calls(cycle) {
        for forbidden in [
            "instance-method",
            "cinch_nat_cmp",
            "cinch_int_cmp",
            "runtime.natCmp",
            "runtime.intCmp",
            "apply",
        ] {
            assert!(!line.contains(forbidden), "{driver}: {line}");
        }
    }
}

#[test]
fn pipeline_io() {
    let source = common::cinch_corpus::source("fold_loops", "pipeline_io");
    let (exit, output, ir) = run_specialized(source).unwrap();
    assert_eq!(exit, 0, "{output}");
    assert_eq!(output, "rmfcrmfcrmfrmfc".repeat(2));
    check_loops(&ir, "pull", &[4], Some(3));
    require_direct_comparisons(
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
    check_loops(&ir, "steps", &[1], Some(3));
}

#[test]
fn buffered() {
    let source = common::cinch_corpus::source("fold_loops", "buffered");
    let (exit, output, ir) = run_project_with_ir(source).unwrap();
    assert_eq!((exit, output.as_str()), (0, "rrrwrrrwrrwrrrwrrrwrrw"));
    check_loops(&ir, "pull", &[3], Some(5));
}

#[test]
fn buffered_pure() {
    let source = common::cinch_corpus::source("fold_loops", "buffered_pure");
    let (exit, output, ir) = run_project_with_ir(source).unwrap();
    assert_eq!((exit, output.as_str()), (0, ""));
    check_loops(&ir, "steps", &[0], Some(5));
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
            assert!(!matches_driver(op, driver), "{driver}: {cycle:?}");
            for forbidden in ["cinch_ev_", ".checked", ".visit", "alloc", "apply"] {
                assert!(!op.contains(forbidden), "{driver}: {cycle:?}");
            }
        }
    }
}

#[test]
fn operation_exit_leaves_the_success_cycle_free_of_handler_work() {
    let source = common::cinch_corpus::source("fold_loops", "operation_exit");
    let (exit, output, ir) = run_specialized(source).unwrap();
    assert_eq!((exit, output.as_str()), (0, ""));
    if common::external_frontend::configured().unwrap().is_none() {
        for driver in ["pull", ".manual"] {
            let body = driver_body(&ir, driver);
            assert!(direct_callbacks(body), "unresolved callback in {driver}");
            let cycle = cycle_paths(body, true).expect("no ordinary path back to the header");
            require_cycle_comparisons(driver, &cycle, &[("eq", 0, 1), ("eq", 3, 1)]);
            for call in cycle_calls(&cycle) {
                for forbidden in ["runtime.ev", ".checked", "alloc", driver] {
                    assert!(!call.contains(forbidden), "{driver}: {call}");
                }
            }
        }
        return;
    }
    check_operation_cycles(&ir, &["fold$2dpull", ".manual"]);
    require_direct_comparisons(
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

fn run_fixture(name: &str) -> (i32, String, String) {
    let source = common::cinch_corpus::source("fold_loops", name);
    let files = common::cinch_corpus::project_files("fold_loops", source);
    common::source_frontend::run_project_ir_at_scope(&files, true).unwrap()
}

#[test]
fn foldable_method_matches_the_handwritten_list_loop() {
    let (exit, output, ir) = run_fixture("listcost");
    assert_eq!((exit, output.as_str()), (0, "xxxx"));
    check_loops(&ir, "list-until", &[1], Some(2));
    let driver = if ir.contains("list$2duntil") {
        "list$2duntil"
    } else {
        "list-until"
    };
    require_direct_comparisons(&ir, &[driver, ".manual"], &[("eq", 2, 1)]);
}

#[test]
fn method_delegates_preserve_parameter_identity_and_order() {
    let (exit, output, _) = run_fixture("delegates");
    assert_eq!((exit, output.as_str()), (0, "aba"));
}

#[test]
fn product_of_effectful_consumers() {
    let (exit, output, ir) = run_fixture("product");
    assert_eq!((exit, output), (0, "rscrscrscr".repeat(2)));
    check_loops(&ir, "reduce", &[3], Some(3));
    require_direct_comparisons(&ir, &["reduce", ".manual"], &[("eq", 0, 1)]);
}

#[test]
fn combined_folds() {
    let (exit, output, ir) = run_fixture("combined");
    assert_eq!((exit, output), (0, "rscrscrscr".repeat(2)));
    check_loops(&ir, "reduce", &[3], Some(3));
    require_direct_comparisons(&ir, &["reduce", ".manual"], &[("eq", 0, 1)]);
    // The IO action's generic partial-application entry can allocate.
    // In the actual caller the very first call must enter the worker.
    let defs = definitions(&ir);
    let mut callers = defs.iter().filter(|(name, body)| {
        name.contains(".main")
            && calls(body).any(|n| n.contains(".reduce") || n.contains("$2ereduce"))
    });
    let (_, body) = callers.next().expect("missing product caller");
    assert!(callers.next().is_none());
    let first = calls(body).next().unwrap();
    assert!(
        first.contains(".reduce") || first.contains("$2ereduce"),
        "setup call {first}"
    );
}

#[test]
fn nested_products_skip_and_initialize_strictly() {
    let (exit, output, _) = run_fixture("composed");
    assert_eq!((exit, output.as_str()), (0, "lr"));
}

#[test]
fn product_aborts_before_the_second_consumer() {
    let (exit, output, _) = run_fixture("product_throw");
    assert_eq!((exit, output.as_str()), (0, ""));
}

#[test]
fn incremental_cancellation_skips_flush() {
    let (exit, output, _) = run_fixture("cancel");
    assert_eq!((exit, output.as_str()), (0, "rfwrfwrfre"));
}

#[test]
fn incremental_pairs() {
    let (exit, output, ir) = run_fixture("pairs");
    assert_eq!((exit, output), (0, "rfrfwrrfrfwrfrew".repeat(2)));
    check_loops(&ir, "pull", &[5], Some(3));
    let driver = if ir.contains("fold$2dpull") {
        "fold$2dpull"
    } else {
        "pull"
    };
    require_direct_comparisons(
        &ir,
        &[driver, ".manual"],
        &[("eq", 0, 2), ("eq", 4, 1), ("eq", 65, 1), ("eq", 1, 1)],
    );
}

#[test]
fn transducers_and_pull_match_one_manual_loop() {
    let (exit, output, ir) = run_fixture("directions");
    assert_eq!((exit, output), (0, "rmfcrmfcrmfrmfc".repeat(3)));
    check_against_manual(&ir, "pull", &[4, 4], Some(2), 2);
    let defs = definitions(&ir);
    let roots: Vec<_> = entry_calls(&defs)
        .into_iter()
        .filter(|n| n.contains("pull") || n.contains("fold$2dpull") || n.contains(".manual"))
        .collect();
    assert_eq!(roots.len(), 3);
    require_direct_comparisons(&ir, &roots, &[("eq", 0, 1), ("ne", 6, 1), ("eq", 5, 1)]);
}

#[test]
fn structural_recursion_shapes() {
    let source = common::cinch_corpus::source("fold_loops", "structural");
    let (exit, output, ir) = run_specialized(source).unwrap();
    assert_eq!((exit, output.as_str()), (0, ""));
    let sum = if ir.contains("right$2dtotal") {
        ".right$2dtotal"
    } else {
        ".right-total"
    };
    for driver in [".walk", ".build", ".increment", sum, ".multiply", ".scaled", ".offset", ".suffix"] {
        let cycle = driver_cycle(&ir, driver);
        assert!(
            cycle_calls(&cycle).iter().all(|n| !n.contains(driver)),
            "recursive call in {driver}"
        );
    }
}

#[test]
fn learning_example_cps_and_object_algebra() {
    let lesson = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../learn/05-recursion-and-collections.md"),
    )
    .unwrap();
    let source = lesson
        .split_once("# Choose what happens next")
        .unwrap()
        .1
        .split_once("```cinch\n")
        .unwrap()
        .1
        .split_once("```")
        .unwrap()
        .0;
    let (exit, output, ir) = run_project_with_ir(source).unwrap();
    assert_eq!((exit, output.as_str()), (0, ""));
    let defs = definitions(&ir);
    let main = defs
        .iter()
        .find(|(name, _)| name.ends_with(".main"))
        .unwrap()
        .1;
    for callee in calls(main) {
        assert!(
            !allocation(callee)
                && !callee.contains("apply")
                && !callee.contains(".invoice")
                && !callee.contains(".with-fee")
                && !callee.contains(".with$2dfee"),
            "residual callback work {callee}"
        );
    }
}

#[test]
fn callback_values_preserve_strict_arguments_and_captures() {
    let source = common::cinch_corpus::source("fold_loops", "callback_values");
    let (exit, output) = run_project_source_io(source, b"", &[]).unwrap();
    assert_eq!((exit, output.as_str()), (0, "abcde"));
}

// Run paired_fold_timings with --ignored on the selected frontend. Timing
// is diagnostic. The non-timing tests above enforce code shape in CI.
#[test]
#[ignore = "paired native timing experiment"]
fn paired_fold_timings() {
    use std::{process::Command, time::Instant};
    let source = common::cinch_corpus::source("fold_loops", "timing");
    let files = common::cinch_corpus::project_files("fold_loops", source);
    let dir = common::project("fold-timing", &files);
    let exe = dir.join("program");
    assert_eq!(
        common::build_executable_with_profile(
            &dir,
            "Main.cinch",
            &exe,
            &cinch::core::TargetProfile::native()
        )
        .unwrap(),
        0
    );
    let modes = [
        "manual",
        "pull",
        "push",
        "direct",
        "product",
        "catch",
        "throw",
        "checked-direct",
        "checked-product",
    ];
    let mut order = modes;
    for round in 0..=20 {
        order.rotate_left(1);
        let mut row = BTreeMap::new();
        for index in 0..order.len() {
            let mode = order[if round % 2 == 0 {
                index
            } else {
                order.len() - index - 1
            }];
            let start = Instant::now();
            let status = Command::new(&exe).arg(mode).status().unwrap();
            let micros = start.elapsed().as_micros();
            assert!(status.success(), "{mode}: {status}");
            row.insert(mode, micros);
        }
        if round != 0 {
            println!("microseconds {row:?}");
        }
    }
    common::cleanup(&dir);
}

#[test]
fn product_inside_a_comparison() {
    let (exit, output, ir) = run_fixture("result_context");
    assert_eq!((exit, output.as_str()), (0, ""));
    check_loops(&ir, "reduce", &[0], Some(3));
    require_direct_comparisons(&ir, &["reduce", ".manual"], &[("eq", 0, 1)]);
}

#[test]
fn product_under_a_handler() {
    let (exit, output, ir) = run_fixture("product_checked");
    assert_eq!((exit, output.as_str()), (0, ""));
    if common::external_frontend::configured().unwrap().is_some() {
        check_resumable_cycle(&ir, "$2ereduce", &[("eq", 0, 1), ("eq", 1, 1), ("eq", 9999, 1)]);
    }
}

// A generic operation site has both a dispatch path and an ordinary
// path back to the header. Check every non-operation path as before,
// and independently check the full cycle for indirect callbacks.
fn check_resumable_cycle(ir: &str, driver: &str, comparisons: &[(&str, u64, usize)]) {
    let body = driver_body(ir, driver);
    assert!(direct_callbacks(body), "indirect callback in {driver}");
    let full = cycle_calls(&cycle_lines(body).unwrap());
    assert!(full.contains(&"cinch_ev_lookup"));
    for callee in full {
        for forbidden in [driver, ".visit", ".checked", "alloc", "cinch_nat_cmp", "cinch_int_cmp",
                          "instance-method", "cinch_ev_yield_extend"] {
            assert!(!callee.contains(forbidden), "{driver}: {callee}");
        }
    }
    let ordinary = cycle_paths(body, true).expect("missing operation-free back edge");
    for callee in cycle_calls(&ordinary) {
        assert!(!callee.contains("cinch_ev_"), "{driver}: {callee}");
    }
    require_cycle_comparisons(driver, &ordinary, comparisons);
}

#[test]
fn conditional_operation_preserves_multiple_resumptions() {
    let (exit, output, ir) = run_fixture("operation_let");
    assert_eq!((exit, output.as_str()), (0, ""));
    if common::external_frontend::configured().unwrap().is_some() {
        check_resumable_cycle(&ir, ".walk", &[("eq", 0, 1), ("eq", 2, 1)]);
    }
}

// A per-callee specialization limit used to count unrelated definitions.
// The last guarded loop in a large module still needs a bounded stack.
#[test]
fn guarded_loops_do_not_compete_for_stack_safety() {
    let source = common::cinch_corpus::source("fold_loops", "guarded_loops_do_not_compete_for_stack_safety");
    let (exit, output) = run_project_source_io(source, b"", &[]).unwrap();
    assert_eq!((exit, output.as_str()), (0, ""));
}

#[test]
fn guarded_constructor_under_separate_compilation() {
    let source = common::cinch_corpus::source("fold_loops", "operation_exit");
    let (exit, output, ir) = run_project_with_ir(source).unwrap();
    assert_eq!((exit, output.as_str()), (0, ""));
    if common::external_frontend::configured().unwrap().is_some() {
        check_operation_cycles(&ir, &["fold$2dpull"]);
        return;
    }
    let body = driver_body(&ir, "pull");
    let cycle = cycle_paths(body, true).expect("no ordinary path back to the header");
    for call in cycle_calls(&cycle) {
        for forbidden in [".next-item", ".Yield", ".checked", ".More", ".Halt", "alloc", "apply"] {
            assert!(!call.contains(forbidden), "{call} survived on the ordinary path");
        }
    }
}

fn branching_tree_executable(fixture: &str) -> std::path::PathBuf {
    let source = common::cinch_corpus::source("fold_loops", fixture);
    let dir = common::project(fixture, &[("Main.cinch", source)]);
    let exe = dir.join("program");
    let profile = cinch::core::TargetProfile::native();
    assert_eq!(
        common::build_executable_with_profile(&dir, "Main.cinch", &exe, &profile).unwrap(),
        0
    );
    exe
}

fn check_tree_loops(ir: &str, workers: &[&str]) {
    // The argument dispatcher reaches the workers through run and check.
    let defs = definitions(ir);
    let mut pending: Vec<_> = entry_calls(&defs).into_iter().collect();
    let mut seen = BTreeSet::new();
    let mut loops = BTreeSet::new();
    while let Some(name) = pending.pop() {
        let Some(body) = defs.get(name) else { continue };
        if !seen.insert(name) {
            continue;
        }
        pending.extend(calls(body));
        for &mode in workers {
            if name.contains(mode) {
                if let Some(cycle) = cycle_lines(body) {
                    assert!(cycle_calls(&cycle).iter().all(|callee| {
                        !callee.contains(mode) && !callee.contains("cinch_ev_yield_extend")
                    }), "{name}");
                    assert!(!cycle.iter().any(|line| line.contains(" = alloca ")), "{name}");
                    loops.insert(mode);
                }
            }
        }
    }
    assert_eq!(loops, workers.iter().copied().collect());
}

#[test]
fn branching_tree_on_a_small_stack() {
    let exe = branching_tree_executable("branching_tree");
    let ir = std::fs::read_to_string(exe.with_extension("ll")).unwrap();
    check_tree_loops(&ir, &[".machine", ".manual"]);
    assert!(std::process::Command::new(&exe).status().unwrap().success());
    for shape in ["left", "right", "balanced"] {
        let mut allocated = BTreeMap::new();
        for mode in ["machine", "manual", "original"] {
            if mode == "original" && shape != "balanced" {
                continue;
            }
            let out = std::process::Command::new(&exe)
                .args([mode, shape])
                .env("CINCH_STACK_SIZE", "256K")
                .env("CINCH_LEAK_CHECK", "1")
                .env("CINCH_ALLOC_STATS", "1")
                .output()
                .unwrap();
            let stats = String::from_utf8_lossy(&out.stderr);
            eprintln!("{mode} {shape} {stats}");
            assert!(
                out.status.success(),
                "{mode} {shape} {:?}: {stats}",
                out.status
            );
            let bytes = stats
                .lines()
                .find(|line| line.starts_with("cinch-alloc:"))
                .and_then(|line| {
                    line.split_whitespace()
                        .find_map(|s| s.strip_prefix("bytes="))
                })
                .expect("runtime did not report allocation")
                .parse::<u64>()
                .unwrap();
            allocated.insert(mode, bytes);
        }
        // Both totals include building exactly the same tree.
        assert!(
            allocated["machine"] <= allocated["manual"],
            "{shape}: {allocated:?}"
        );
    }
    common::cleanup(exe.parent().unwrap());
}

#[test]
#[ignore = "paired native timing experiment"]
fn branching_tree_timings() {
    use std::{process::Command, time::Instant};
    let exe = branching_tree_executable("branching_tree");
    for shape in ["left", "right", "balanced"] {
        let mut order = ["machine", "manual"];
        for round in 0..=20 {
            let mut row = BTreeMap::new();
            for mode in order {
                let start = Instant::now();
                let status = Command::new(&exe)
                    .args([mode, shape])
                    .env("CINCH_STACK_SIZE", "256K")
                    .status()
                    .unwrap();
                let micros = start.elapsed().as_micros();
                assert!(status.success(), "{mode} {shape}: {status}");
                row.insert(mode, micros);
            }
            if round > 0 {
                println!("microseconds {shape} {row:?}");
            }
            order.reverse();
        }
    }
    common::cleanup(exe.parent().unwrap());
}

#[test]
fn branching_tree_effects_discard_or_replay_pending_frames() {
    let exe = branching_tree_executable("branching_tree_effects");
    let ir = std::fs::read_to_string(exe.with_extension("ll")).unwrap();
    let scalar = if ir.contains(".ask$2dmany") { ".ask$2dmany" } else { ".ask-many" };
    check_tree_loops(&ir, &[".machine", scalar, ".counted$handled"]);
    let out = std::process::Command::new(&exe)
        .env("CINCH_STACK_SIZE", "256K")
        .env("CINCH_RC_DEBUG", "1")
        .env("CINCH_LEAK_CHECK", "1")
        .output()
        .unwrap();
    common::cleanup(exe.parent().unwrap());
    assert!(out.status.success(), "{out:?}");
}

#[test]
fn imported_callback_capture_relations() {
    let source = common::cinch_corpus::source("fold_loops", "dispatch_client");
    let files = common::cinch_corpus::project_files("fold_loops", source);
    for rename in [false, true] {
        let inputs: Vec<_> = files
            .iter()
            .map(|(path, src)| {
                let code = if rename {
                    src.replace("choose-step", "select-action")
                        .replace("shift", "offset-by")
                        .replace("scale", "multiply-by")
                        .replace("walk-values", "consume-values")
                } else {
                    src.to_string()
                };
                (*path, code)
            })
            .collect();
        let refs: Vec<_> = inputs
            .iter()
            .map(|(path, src)| (*path, src.as_str()))
            .collect();
        let (exit, output, _) =
            common::source_frontend::run_project_ir_at_scope(&refs, true).unwrap();
        assert_eq!((exit, output.as_str()), (0, "xyxyxyxy"));
    }
}

#[test]
fn imported_callback_capture_summary() {
    use common::external_frontend;
    use serde_json::json;
    let Some(frontend) = external_frontend::configured().unwrap() else {
        return;
    };
    let source = common::cinch_corpus::source("fold_loops", "dispatch_factory");
    let dir = common::project("callback-summary", &[("Main.cinch", source)]);
    let obj = dir.join("factory.o");
    // Reuse both paths. Only which parameter is captured changes.
    for (original, slots) in [(true, json!([[2], [1]])), (false, json!([[1], [2]]))] {
        if !original {
            let changed = common::cinch_corpus::source("fold_loops", "dispatch_factory_changed");
            assert_ne!(changed, source);
            std::fs::write(dir.join("Main.cinch"), changed).unwrap();
        }
        let status = external_frontend::drive(
            &frontend,
            cinch::driver::Mode::EmitObject,
            &dir,
            "Main.cinch",
            Some(obj.clone()),
        )
        .unwrap();
        assert_eq!(status, 0);
        let doc: serde_json::Value = serde_json::from_str(&common::object_metadata(&obj)).unwrap();
        let units = doc["units"].as_array().unwrap();
        let lookup = |symbol: &str| units.iter().find(|u| u["symbol"] == symbol).unwrap();
        let factory = lookup("Main.choose-step");
        assert_eq!(factory["lss"]["ret_closed"], true, "{factory}");
        assert_eq!(
            factory["lss"]["ret_targets"],
            json!([["Main.scale", 1, 2], ["Main.shift", 1, 2]])
        );
        assert_eq!(factory["lss"]["ret_capture_params"], slots);
        let reversed = lookup("Main.reversed");
        assert_eq!(
            reversed["lss"]["ret_targets"],
            json!([["Main.blend", 2, 3]])
        );
        assert_eq!(reversed["lss"]["ret_capture_params"], json!([[1, 0]]));
        for symbol in ["Main.ambiguous", "Main.computed", "Main.apply-unknown"] {
            let unit = lookup(symbol);
            assert_ne!(unit["lss"]["ret_closed"], true, "{unit}");
            assert!(unit["lss"]["ret_capture_params"].is_null(), "{unit}");
        }
    }
    common::cleanup(&dir);
}

// Object unit names are byte-escaped LLVM globals. Check the actual call
// (including a possible borrowed entry), ignoring the closure address getter.
fn check_layout_arm(body: &str, module: &str, target: &str, slots: usize) -> bool {
    let symbol = format!("fixture/layout_{module}.{target}");
    let encode = |name: &str| {
        name.bytes()
            .map(|b| format!("\\{b:02X}"))
            .collect::<String>()
    };
    let owned = encode(&symbol);
    let lent = encode(&format!("{symbol}.lent"));
    let lines: Vec<_> = body.lines().collect();
    let Some(position) = lines
        .iter()
        .position(|line| calls(line).any(|c| c == owned || c == lent))
    else {
        return false;
    };
    let mut reads: Vec<_> = lines[..position]
        .iter()
        .rev()
        .take_while(|line| !line.ends_with(':'))
        .filter(|line| line.contains("getelementptr i64"))
        .map(|line| {
            line.split_whitespace()
                .last()
                .unwrap()
                .parse::<usize>()
                .unwrap()
        })
        .collect();
    reads.reverse();
    assert_eq!(
        reads,
        (3..3 + slots).collect::<Vec<_>>(),
        "wrong closure layout for {symbol} in {body}"
    );
    true
}

#[test]
fn imported_layout_join() {
    use common::cinch_corpus::{project_files, source};
    for (case, expected) in [
        ("layout_client", "abab"),
        ("layout_empty", "abab"),
        ("layout_wide", ""),
    ] {
        let files = project_files("fold_loops", source("fold_loops", case));
        for renamed in [false, true] {
            let inputs: Vec<_> = files
                .iter()
                .map(|(path, src)| {
                    let code = if renamed {
                        src.replace("make-short", "single-factory")
                            .replace("make-long", "pair-factory")
                            .replace("make-empty", "plain-factory")
                            .replace("double-value", "twice")
                            .replace("add-offset", "translate")
                            .replace("weighted", "score")
                    } else {
                        src.to_string()
                    };
                    (*path, code)
                })
                .collect();
            let refs: Vec<_> = inputs
                .iter()
                .map(|(path, src)| (*path, src.as_str()))
                .collect();
            let (exit, output, ir) =
                common::source_frontend::run_project_ir_at_scope(&refs, true).unwrap();
            assert_eq!((exit, output.as_str()), (0, expected));
            if common::external_frontend::configured().unwrap().is_some() {
                let key = if case != "layout_wide" {
                    ".check$2dlayout"
                } else {
                    ".widened"
                };
                let defs = definitions(&ir);
                let mut workers = defs
                    .iter()
                    .filter(|(name, _)| {
                        (name.contains(key) || (case != "layout_wide" && name.contains(".trial")))
                            && !name.contains(".app")
                            && !name.contains("$ll")
                    })
                    .peekable();
                assert!(
                    workers.peek().is_some(),
                    "missing {key} in {:?}",
                    defs.keys()
                );
                // Partial evaluation may inline the join into a trial worker.
                // Inspect every surviving arm and require both across the set.
                let mut seen = (false, false);
                for (name, body) in workers {
                    let indirect = calls(body).any(|callee| callee == "__apply");
                    assert_eq!(indirect, case == "layout_wide", "{name}: {body}");
                    if case != "layout_wide" {
                        let (short, slots) = match (case, renamed) {
                            ("layout_empty", true) => ("twice", 0),
                            ("layout_empty", false) => ("double-value", 0),
                            (_, true) => ("translate", 1),
                            (_, false) => ("add-offset", 1),
                        };
                        seen.0 |= check_layout_arm(body, "short", short, slots);
                        seen.1 |= check_layout_arm(
                            body,
                            "long",
                            if renamed { "score" } else { "weighted" },
                            2,
                        );
                    }
                }
                if case != "layout_wide" {
                    assert_eq!(seen, (true, true), "{case} lost a worker");
                }
            }
        }
    }
}

#[test]
fn recursive_callback_shape() {
    use common::cinch_corpus::{project_files, source};
    for case in [
        "shape_values",
        "shape_change",
        "shape_mixed",
        "shape_switch",
        "choice_consumer",
        "computed_prefix",
    ] {
        let fixture = if case == "computed_prefix" {
            "choice_consumer"
        } else {
            case
        };
        let files = project_files("fold_loops", source("fold_loops", fixture));
        for renamed in [false, true] {
            let inputs: Vec<_> = files
                .iter()
                .map(|(path, src)| {
                    let src = if case == "computed_prefix" {
                        src.replace("add-offset k else", "add-offset (k + 1) else")
                            .replace("== 752", "== 784")
                    } else {
                        src.to_string()
                    };
                    let code = if renamed {
                        src.replace("make-short", "create-step")
                            .replace("add-offset", "translate")
                            .replace("make-long", "build-step")
                            .replace("weighted", "score")
                            .replace("fold-count", "drain")
                            .replace("rotate", "advance")
                            .replace("choose", "select-step")
                            .replace("scaled", "multiply")
                    } else {
                        src
                    };
                    (*path, code)
                })
                .collect();
            let refs: Vec<_> = inputs
                .iter()
                .map(|(path, src)| (*path, src.as_str()))
                .collect();
            let (exit, output, ir) =
                common::source_frontend::run_project_ir_at_scope(&refs, true).unwrap();
            assert_eq!((exit, output.as_str()), (0, ""));
            if common::external_frontend::configured().unwrap().is_none() {
                continue;
            }

            let key = match (!matches!(case, "shape_change" | "shape_switch"), renamed) {
                (true, false) => ".fold$2dcount",
                (true, true) => ".drain",
                (false, false) => ".rotate",
                (false, true) => ".advance",
            };
            let defs = definitions(&ir);
            let loops: Vec<_> = defs
                .iter()
                .filter(|(name, _)| name.contains(key))
                .filter_map(|(_, body)| cycle_lines(body).map(|lines| (*body, lines)))
                .collect();
            let split = matches!(case, "shape_mixed" | "choice_consumer");
            assert_eq!(
                loops.len(),
                if split { 2 } else { 1 },
                "{case}: {:?}",
                defs.keys()
            );
            let slot = |line: &str, index| {
                line.contains("getelementptr i64") && line.ends_with(&format!(", i64 {index}"))
            };
            let comparison = |line: &str| line.contains("%cloeq") && line.contains("icmp eq");
            if split {
                let guards = defs
                    .iter()
                    .filter(|(name, _)| name.contains(key))
                    .flat_map(|(_, body)| body.lines())
                    .filter(|line| comparison(line))
                    .count();
                assert_eq!(guards, 1, "{case}");
            }
            let mut wide = 0;
            for (body, lines) in loops {
                let generic = case == "computed_prefix";
                assert_eq!(
                    cycle_calls(&lines).contains(&"__apply"),
                    generic,
                    "{case}: {body}"
                );
                assert_eq!(
                    lines.iter().any(|line| comparison(line)),
                    case == "shape_switch",
                    "{body}"
                );
                if generic {
                    continue;
                }
                let reads = if case == "shape_switch" { 2 } else { 1 };
                assert_eq!(
                    body.lines().filter(|line| slot(line, 3)).count(),
                    reads,
                    "{body}"
                );
                let changing = matches!(case, "shape_change" | "shape_switch");
                assert_eq!(
                    lines.iter().filter(|line| slot(line, 3)).count(),
                    if changing { reads } else { 0 },
                    "{body}"
                );
                wide += body.lines().filter(|line| slot(line, 4)).count();
                assert_eq!(
                    lines.iter().any(|line| slot(line, 4)),
                    case == "shape_switch",
                    "{body}"
                );
            }
            assert_eq!(
                wide,
                usize::from(matches!(case, "shape_mixed" | "shape_switch"))
            );
        }
    }
}

#[test]
fn recursive_callback_shape_rebuild() {
    use common::cinch_corpus::{project_files, source};
    let files = project_files("fold_loops", source("fold_loops", "choice_consumer"));
    let dir = common::project("choice_rebuild", &files);
    let exe = dir.join("program");
    let profile = cinch::core::TargetProfile::native();
    let factory = dir.join("fixture/dispatch_source.cinch");
    let original = std::fs::read_to_string(&factory).unwrap();
    // Same module, signature, consumer bytes and build directory. The conditional
    // prefix preserves these outputs but can no longer be projected from k.
    let computed = original.replace("add-offset k else", "add-offset (if k == 0 then 1 else k) else");
    assert_ne!(original, computed);
    for code in [&original, &computed, &original] {
        std::fs::write(&factory, code).unwrap();
        assert_eq!(
            common::build_executable_with_profile(&dir, "Main.cinch", &exe, &profile).unwrap(),
            0
        );
        assert!(std::process::Command::new(&exe)
            .env("CINCH_LEAK_CHECK", "1")
            .env("CINCH_RC_DEBUG", "1")
            .status()
            .unwrap()
            .success());
        if common::external_frontend::configured().unwrap().is_some() {
            let ir = std::fs::read_to_string(exe.with_extension("ll")).unwrap();
            let defs = definitions(&ir);
            let generic = code == &computed;
            let loops: Vec<_> = defs.iter()
                .filter(|(name, _)| name.contains(".fold$2dcount"))
                .filter_map(|(_, body)| cycle_lines(body))
                .collect();
            assert_eq!(loops.len(), if generic { 1 } else { 2 });
            for lines in loops {
                assert_eq!(cycle_calls(&lines).contains(&"__apply"), generic);
            }
        }
    }
    common::cleanup(&dir);
}

#[test]
fn versioned_callback() {
    use common::cinch_corpus::{project_files, source};
    for (case, changing) in [("version_pair", false), ("version_transfer", true)] {
        let files = project_files("fold_loops", source("fold_loops", case));
        for renamed in [false, true] {
            let inputs: Vec<_> = files
                .iter()
                .map(|(path, src)| {
                    let code = if renamed {
                        src.replace("consume", "walk")
                            .replace("choose", "select-step")
                            .replace("add-offset", "shift")
                            .replace("scaled", "multiply")
                    } else {
                        src.to_string()
                    };
                    (*path, code)
                })
                .collect();
            let refs: Vec<_> = inputs.iter().map(|(p, s)| (*p, s.as_str())).collect();
            let (exit, output, ir) =
                common::source_frontend::run_project_ir_at_scope(&refs, true).unwrap();
            assert_eq!((exit, output.as_str()), (0, ""));
            if common::external_frontend::configured().unwrap().is_none() {
                continue;
            }

            let key = if renamed { ".walk" } else { ".consume" };
            let defs = definitions(&ir);
            let mut pending: Vec<_> = entry_calls(&defs).into_iter().collect();
            let mut seen = BTreeSet::new();
            let mut headers = 0;
            let mut guards = 0;
            while let Some(name) = pending.pop() {
                if !seen.insert(name) {
                    continue;
                }
                let Some(body) = defs.get(name) else { continue };
                pending.extend(calls(body));
                let comparison = |line: &str| line.contains("%cloeq") && line.contains("icmp eq");
                guards += body.lines().filter(|line| comparison(line)).count();
                if !name.contains(key) {
                    continue;
                }
                if let Some(lines) = cycle_lines(body) {
                    headers += 1;
                    assert!(!cycle_calls(&lines).contains(&"__apply"), "{name}");
                    assert_eq!(lines.iter().any(|line| comparison(line)), changing, "{name}");
                    if !changing {
                        assert!(!lines.iter().any(|line| line.contains("getelementptr i64") &&
                            line.ends_with(", i64 3")), "{name}");
                    }
                }
            }
            // One or two caller contexts, each eligible for at most two versions.
            assert!((1..=4).contains(&headers), "{case} {headers}");
            if !changing {
                assert!((1..=2).contains(&guards), "{case} {guards}");
                assert_eq!(headers, 2 * guards);
            }
        }
    }
}

#[test]
fn multi_arg_three_way_and_cross_version_transfer_loops_specialize() {
    let src = common::cinch_corpus::source("fold_loops", "dispatch_multi_and_transfer");
    let (exit, output, ir) =
        common::source_frontend::run_project_ir_at_scope(&[("Main.cinch", src)], true).unwrap();
    assert_eq!((exit, output.as_str()), (0, ""));
    if common::external_frontend::configured().unwrap().is_none() {
        return;
    }
    let defs = definitions(&ir);
    let fold_versions: Vec<_> = defs
        .iter()
        .filter(|(name, _)| name.contains("fold$2dbin3$dispatch"))
        .collect();
    assert_eq!(
        fold_versions.len(),
        3,
        "expected 3 specialized loop versions for 3-target binary fold"
    );
    for (name, body) in fold_versions {
        let lines = cycle_lines(body).expect("expected loop cycle in fold-bin3 version");
        assert!(!cycle_calls(&lines).contains(&"__apply"), "{name}");
        assert!(
            !lines.iter().any(|l| l.contains("%cloeq") && l.contains("icmp eq")),
            "{name} still tests closure tag inside hot loop"
        );
    }

    let phase_versions: Vec<_> = defs
        .iter()
        .filter(|(name, _)| name.contains("phase$2dloop$dispatch"))
        .collect();
    assert_eq!(
        phase_versions.len(),
        2,
        "expected 2 specialized loop versions for phase-transfer loop"
    );
    for (name, body) in phase_versions {
        let lines = cycle_lines(body).expect("expected loop cycle in phase-loop version");
        assert!(!cycle_calls(&lines).contains(&"__apply"), "{name}");
        assert!(
            !lines.iter().any(|l| l.contains("%cloeq") && l.contains("icmp eq")),
            "{name} still tests closure tag inside hot loop"
        );
    }
}

#[test]
fn countdown_preserves_order_short_tails_and_exact_pull_demand() {
    // The rolling accumulator checks element order at lengths 0 through 9.
    // The effectful producer marks n == 3 with 'x'. Both cuts stop at
    // n == 4, so only the complete run may print 'x' or the End marker.
    let (exit, output, ir) = run_fixture("countdown");
    assert_eq!(exit, 0);
    assert_eq!(output, [".", "....", "x..!"].concat());
    check_fused_drains(&ir, &["all-items", "prefix"], Some(2));
}

#[test]
fn simulated_callback_keeps_user_lets_and_forwarded_fields() {
    let (exit, output, ir) = run_fixture("clause_bindings");
    assert_eq!((exit, output.as_str()), (0, ""));
    check_fused_drains(&ir, &["factory", "direct"], None);
}

// Follow only the pure drains called from the named entries. The effectful
// drain may still need a closure, and a scalar worker may have a tail stub.
fn check_fused_drains(ir: &str, entries: &[&str], arity: Option<usize>) {
    if common::external_frontend::configured().unwrap().is_none() {
        return;
    }
    let defs = definitions(ir);
    let is_drain = |name: &str| name.starts_with("cinch.typed.m.Main.drain$worker");
    let mut seen = BTreeSet::new();
    for entry in entries {
        let name = format!("cinch.typed.m.Main.{}", entry.replace('-', "$2d"));
        let body = defs[name.as_str()];
        let worker = calls(body)
            .find(|callee| is_drain(callee))
            .unwrap_or_else(|| panic!("no direct fused drain in {body}"));
        if let Some(expected) = arity {
            let signature = defs[worker].lines().next().unwrap();
            let params = signature.split_once('(').unwrap().1.split_once(')').unwrap().0;
            assert_eq!(params.split(',').count(), expected, "{signature}");
            assert!(params.split(',').all(|p| p.trim().starts_with("i64 ")), "{signature}");
        }
        let mut pending = vec![body];
        while let Some(body) = pending.pop() {
            for callee in calls(body) {
                assert!(
                    !allocation(callee) && callee != "__apply" && !callee.starts_with("cinch.typed.rc."),
                    "{name} still uses {callee} in {body}"
                );
                if is_drain(callee) && seen.insert(callee) {
                    pending.push(defs[callee]);
                }
            }
        }
    }
}
