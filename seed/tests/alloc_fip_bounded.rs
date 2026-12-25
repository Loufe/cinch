//! Compile-time safety assertion tests for `#[alloc("bounded(n)")]` and
//! `#[alloc("in-place")]` (functional in-place): positive execution/check cases,
//! negative compile-fail diagnostics, `.cinchif` interface contract facts, and
//! `build/<Entry>.manifest.json` safety summaries.

mod common;

use cinch::check::StageMode;
use cinch::core::TargetProfile;
use cinch::driver::Mode;
use common::source_frontend::{check_source_interfaces, check_sources, run_source};
use std::path::PathBuf;

fn expect_ok(name: &str, src: &str, expected: i32) {
    match run_source(src) {
        Ok(code) => assert_eq!(code, expected, "{name}: expected exit {expected}, got {code}"),
        Err(e) => panic!("{name}: compilation/run failed: {e}"),
    }
}

fn expect_checks(name: &str, src: &str) {
    if let Err(e) = check_sources(src, "Main.cinch") {
        panic!("{name}: expected program to check, got error: {e}");
    }
}

fn expect_err(name: &str, src: &str, needles: &[&str]) {
    match check_sources(src, "Main.cinch") {
        Ok(_) => panic!("{name}: expected error containing {needles:?}, but program checked"),
        Err(e) => {
            for n in needles {
                assert!(e.contains(n), "{name}: error {e:?} does not contain {n:?}");
            }
        }
    }
}

fn write_project(files: &[(&str, &str)]) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("cinch_alloc_fip_{}_{}", std::process::id(), n));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp project dir");
    for (name, src) in files {
        std::fs::write(dir.join(name), src).expect("write module");
    }
    dir
}

// =========================================================================
// `#[alloc("bounded(n)")]`
// =========================================================================

#[test]
fn alloc_bounded_accepts_zero_sequential_branch_max_and_callee_composition() {
    let src = common::cinch_corpus::source("alloc_fip_bounded", "alloc_bounded_accepts_zero_sequential_branch_max_and_callee_composition");
    expect_ok("alloc-bounded-ok", src, 0);
}

// Redirecting walk to a clone removes the last use of the fresh list.
// Its construction can disappear, but the strict prefix must run once.
#[test]
fn ct215_memo_redirect_preserves_strict_prefix() {
    let src = common::cinch_corpus::source("alloc_fip_bounded", "ct215_strict_prefix");
    let (exit, trace) = common::source_frontend::run_project_source_io(src, b"", &[]).unwrap();
    assert_eq!((exit, trace.as_str()), (0, "x"));
}

#[test]
fn alloc_bounded_rejects_exceeding_bound_sequential_and_branch() {
    expect_err(
        "alloc-bounded-seq-exceed",
        common::cinch_corpus::source("alloc_fip_bounded", "alloc_bounded_rejects_exceeding_bound_sequential_and_branch"),
        &["bounded(2)", "3", "above the bound of 2"],
    );

    expect_err(
        "alloc-bounded-branch-exceed",
        common::cinch_corpus::source("alloc_fip_bounded", "alloc_bounded_rejects_exceeding_bound_sequential_and_branch_2"),
        &["bounded(1)", "2", "above the bound of 1"],
    );

    expect_err(
        "alloc-bounded-callee-sum-exceed",
        common::cinch_corpus::source("alloc_fip_bounded", "alloc_bounded_rejects_exceeding_bound_sequential_and_branch_3"),
        &["bounded(2)", "3", "above the bound of 2"],
    );
}

#[test]
fn alloc_bounded_forbids_unbounded_recursion_allocating_closures_and_unannotated_callees() {
    expect_err(
        "alloc-bounded-unbounded-recursion",
        common::cinch_corpus::source("alloc_fip_bounded", "alloc_bounded_forbids_unbounded_recursion_allocating_closures_and_unannotated_callees"),
        &["bounded(4)", "unbounded recursion"],
    );

    expect_err(
        "alloc-bounded-allocating-closure",
        common::cinch_corpus::source("alloc_fip_bounded", "alloc_bounded_forbids_unbounded_recursion_allocating_closures_and_unannotated_callees_2"),
        &["bounded(4)", "allocating closure"],
    );

    expect_err(
        "alloc-bounded-unannotated-callee",
        common::cinch_corpus::source("alloc_fip_bounded", "alloc_bounded_forbids_unbounded_recursion_allocating_closures_and_unannotated_callees_3"),
        &["bounded(2)", "helper"],
    );

    expect_err(
        "alloc-bounded-bad-arg",
        common::cinch_corpus::source("alloc_fip_bounded", "alloc_bounded_forbids_unbounded_recursion_allocating_closures_and_unannotated_callees_4"),
        &["not an allocation bound"],
    );
}

// =========================================================================
// `#[alloc("in-place")]`
// =========================================================================

#[test]
fn alloc_in_place_accepts_list_tree_pair_value_niche_and_in_place_no_alloc_callees() {
    let src = common::cinch_corpus::source("alloc_fip_bounded", "alloc_in_place_accepts_list_tree_pair_value_niche_and_in_place_no_alloc_callees");
    expect_ok("in-place-valid-suite", src, 0);
}

#[test]
fn alloc_in_place_rejects_fresh_alloc_excess_alloc_arity_mismatch_aliasing_closures_and_allocating_callees() {
    // 1. Fresh constructor allocation without any destructured input.
    expect_err(
        "in-place-fresh-alloc",
        common::cinch_corpus::source("alloc_fip_bounded", "alloc_in_place_rejects_fresh_alloc_excess_alloc_arity_mismatch_aliasing_closures_and_allocating_callees"),
        &["in-place", "Cons"],
    );

    // 2. Net positive allocation: 2 `Cons` allocations vs 1 reuse credit.
    expect_err(
        "in-place-net-positive",
        common::cinch_corpus::source("alloc_fip_bounded", "alloc_in_place_rejects_fresh_alloc_excess_alloc_arity_mismatch_aliasing_closures_and_allocating_callees_2"),
        &["in-place", "Cons"],
    );

    // 3. Arity mismatch: 1-field credit cannot satisfy 2-field constructor.
    expect_err(
        "in-place-arity-mismatch",
        common::cinch_corpus::source("alloc_fip_bounded", "alloc_in_place_rejects_fresh_alloc_excess_alloc_arity_mismatch_aliasing_closures_and_allocating_callees_3"),
        &["in-place", "B2"],
    );

    // 4. Aliased/still-live scrutinee cannot grant a unique reuse credit.
    expect_err(
        "in-place-aliased-scrutinee",
        common::cinch_corpus::source("alloc_fip_bounded", "alloc_in_place_rejects_fresh_alloc_excess_alloc_arity_mismatch_aliasing_closures_and_allocating_callees_4"),
        &["in-place", "Cons"],
    );

    // 5. Closure allocation is forbidden inside `#[alloc("in-place")]`.
    expect_err(
        "in-place-closure",
        common::cinch_corpus::source("alloc_fip_bounded", "alloc_in_place_rejects_fresh_alloc_excess_alloc_arity_mismatch_aliasing_closures_and_allocating_callees_5"),
        &["in-place"],
    );

    // 6. Calling an allocating callee (`#[alloc("once")]`) is forbidden inside `#[alloc("in-place")]`.
    expect_err(
        "in-place-allocating-callee",
        common::cinch_corpus::source("alloc_fip_bounded", "alloc_in_place_rejects_fresh_alloc_excess_alloc_arity_mismatch_aliasing_closures_and_allocating_callees_6"),
        &["in-place", "wrap"],
    );
}

// =========================================================================
// `.cinchif` interface contract facts & `build/<Entry>.manifest.json`
// =========================================================================

#[test]
fn alloc_bounded_and_in_place_record_interface_and_manifest_facts() {
    let src = common::cinch_corpus::source("alloc_fip_bounded", "alloc_bounded_and_in_place_record_interface_and_manifest_facts");
    expect_checks("iface-checks", src);
    let ifaces = check_source_interfaces(src, "Main.cinch").expect("interfaces");
    let main_iface = ifaces
        .iter()
        .find(|i| i.module == "Main")
        .expect("Main interface");

    let bounded_fact = main_iface
        .assertions
        .iter()
        .find(|a| a.name == "makeTwo")
        .expect("makeTwo assertion in .cinchif");
    assert!(
        bounded_fact.facts.iter().any(|f| f == "alloc=bounded(2)"),
        "expected alloc=bounded(2) in .cinchif assertions, got {:?}",
        bounded_fact.facts
    );

    let in_place_fact = main_iface
        .assertions
        .iter()
        .find(|a| a.name == "incList")
        .expect("incList assertion in .cinchif");
    assert!(
        in_place_fact.facts.iter().any(|f| f == "alloc=in-place"),
        "expected alloc=in-place in .cinchif assertions, got {:?}",
        in_place_fact.facts
    );

    // Check manifest emission via `drive_with_profile`.
    let dir = write_project(&[("Main.cinch", src)]);
    common::drive_with_profile(
        Mode::Check,
        StageMode::Refresh,
        &dir,
        "Main.cinch",
        None,
        &TargetProfile::native(),
    )
    .expect("drive check");
    let manifest =
        std::fs::read_to_string(dir.join("build/Main.manifest.json")).expect("manifest");
    assert!(
        manifest.contains("\"attribute\":\"alloc=bounded(2)\""),
        "manifest missing alloc=bounded(2): {manifest}"
    );
    assert!(
        manifest.contains("\"attribute\":\"alloc=in-place\""),
        "manifest missing alloc=in-place: {manifest}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn no_alloc_accepts_checked_static_constructors_and_rejects_heap_construction() {
    expect_ok("static-nullary-constructors", common::cinch_corpus::source("alloc_fip_bounded", "no_alloc_accepts_checked_static_constructors_and_rejects_heap_construction"), 0);
    expect_err("heap-constructor-still-allocates", common::cinch_corpus::source("alloc_fip_bounded", "no_alloc_accepts_checked_static_constructors_and_rejects_heap_construction_2"), &["no-allocation", "Payload"]);
}

#[test]
fn issue_328_in_place_call_site_uniqueness_and_bounded_alloc() {
    expect_err(
        "issue-328-shared-arg-in-place-grow",
        common::cinch_corpus::source("alloc_fip_bounded", "issue_328_shared_arg_in_place_grow"),
        &["aliased"],
    );
    expect_err(
        "issue-328-bounded-shared-local-in-place",
        common::cinch_corpus::source("alloc_fip_bounded", "issue_328_bounded_shared_local_in_place"),
        &["shared"],
    );
    expect_err(
        "issue-328-bounded-unrestricted-param-in-place",
        common::cinch_corpus::source("alloc_fip_bounded", "issue_328_bounded_unrestricted_param_in_place"),
        &["shared"],
    );
    expect_ok(
        "issue-328-bounded-unique-fresh-in-place",
        common::cinch_corpus::source("alloc_fip_bounded", "issue_328_bounded_unique_fresh_in_place"),
        0,
    );
}

#[test]
fn issue_340_bounded_rejects_linear_param_and_fresh_outer_with_shared_tail() {
    if common::external_frontend::configured().unwrap().is_none() {
        return;
    }
    expect_err(
        "issue-340-linear-param-in-bounded",
        common::cinch_corpus::source("alloc_fip_bounded", "issue_340_linear_param_in_bounded"),
        &["shared"],
    );
    expect_err(
        "issue-340-fresh-outer-shared-tail",
        common::cinch_corpus::source(
            "alloc_fip_bounded",
            "issue_340_fresh_outer_shared_tail_in_bounded",
        ),
        &["shared"],
    );
    expect_err(
        "issue-340-let-fresh-outer-shared-tail",
        common::cinch_corpus::source(
            "alloc_fip_bounded",
            "issue_340_let_fresh_outer_shared_tail_in_bounded",
        ),
        &["shared"],
    );
}

#[test]
fn issue_339_nested_call_moves_last_use_without_extra_dup() {
    for case in ["issue_339_nested_call_param_move", "issue_339_nested_call_let_move"] {
        let src = common::cinch_corpus::source("alloc_fip_bounded", case);
        if common::external_frontend::configured().unwrap().is_none() {
            expect_ok(case, src, 0);
            continue;
        }
        assert_eq!(header_blocks(case), 1000, "{case}");
    }
}

// Count live and subsequently freed blocks together. A replacement node
// followed by a drop still spends the caller's allocation budget.
fn header_blocks(case: &str) -> usize {
    let src = common::cinch_corpus::source("alloc_fip_bounded", case);
    let dir = write_project(&[("Main.cinch", src)]);
    let exe = dir.join("program");
    assert_eq!(
        common::build_executable_with_profile(
            &dir,
            "Main.cinch",
            &exe,
            &TargetProfile::native(),
        )
        .expect("build executable"),
        0
    );
    let output = std::process::Command::new(&exe)
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_RC_DEBUG", "1")
        .env("CINCH_ALLOC_STATS", "1")
        .output()
        .expect("run executable");
    let log = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success() && log.contains("leaked=0"),
        "{case}: unexpected exit or leak: {log}"
    );
    let blocks: usize = log
        .split_once("header-blocks=")
        .expect("header-blocks stat")
        .1
        .split_whitespace()
        .next()
        .expect("header-blocks count")
        .parse()
        .expect("parse header-blocks");
    common::cleanup(&dir);
    blocks
}

/// CT-197 (#265): path-sensitive `#[alloc("no-alloc-on-ok")]` and
/// `#[alloc("bounded-on-ok(n)")]` contracts accept error-only allocations and
/// zero-alloc tail loops, while rejecting shared-prefix allocations, reentrant
/// self-calls, all-error functions, and unverified callees on the Ok path.
#[test]
fn ct197_path_sensitive_alloc_on_ok_contracts() {
    let ok_src = common::cinch_corpus::source(
        "alloc_fip_bounded",
        "ct197_no_alloc_on_ok_accepts_err_alloc_and_loop",
    );
    expect_ok("ct197_ok", ok_src, 0);

    if common::external_frontend::configured().unwrap().is_none() {
        return;
    }

    for (case, needle) in [
        ("ct197_rejects_shared_prefix_alloc", "above the bound of 0"),
        ("ct197_rejects_reentrant_self_call", "reentrant recursive call"),
        ("ct197_rejects_all_error_function", "reachable non-error return path"),
        ("ct197_rejects_unverified_callee_on_ok", "no verified allocation bound"),
    ] {
        expect_err(
            case,
            common::cinch_corpus::source("alloc_fip_bounded", case),
            &[needle],
        );
    }
}

#[test]
fn ct215_bounded_checks_every_alias_across_branches_and_calls() {
    if common::external_frontend::configured().unwrap().is_none() {
        return;
    }
    for case in [
        "ct215_if_alias",
        "ct215_case_alias",
        "ct215_condition",
        "ct215_tuple",
        "ct215_bounded_on_ok",
        "ct215_alias_helper",
        "ct215_long_chain",
        "ct215_rotating_arguments",
    ] {
        let src = common::cinch_corpus::source("alloc_fip_bounded", case);
        expect_err(case, src, &["in-place", "shared"]);
    }
}

#[test]
fn ct215_retained_aliases_cannot_pay_for_in_place_updates() {
    if common::external_frontend::configured().unwrap().is_none() {
        return;
    }
    for (case, diagnostic) in [
        ("ct215_in_place", "aliased"),
        ("ct215_as_pattern", "aliased"),
        ("ct215_match_credit", "reuse credit"),
        ("ct215_cow_alias", "aliased"),
    ] {
        let src = common::cinch_corpus::source("alloc_fip_bounded", case);
        expect_err(case, src, &["in-place", diagnostic]);
    }
}

#[test]
fn ct215_consuming_and_retained_inputs_have_different_costs() {
    if common::external_frontend::configured().unwrap().is_none() {
        return;
    }
    // Both programs build 257 nodes. Keeping the original list live
    // requires an additional node per element to preserve its old values.
    assert_eq!(header_blocks("ct215_consume"), 257);
    assert_eq!(header_blocks("ct215_retain"), 514);
}

#[test]
fn ct215_exclusive_uses_respect_the_declared_bound_after_specialization() {
    if common::external_frontend::configured().unwrap().is_none() {
        return;
    }
    // One new list cell and the result pair. Specializing the consumer
    // must not materialize the list cell both at entry and inside a clone.
    let blocks = header_blocks("ct215_exclusive");
    assert!(blocks <= 2, "bounded(2) allocated {blocks} blocks");
}

#[test]
fn ct215_fresh_choices_respect_the_declared_bound() {
    if common::external_frontend::configured().unwrap().is_none() {
        return;
    }
    // Both arms are exercised once, each with a one-block budget.
    let blocks = header_blocks("ct215_fresh_choices");
    assert!(blocks <= 2, "two bounded(1) calls allocated {blocks} blocks");
}

#[test]
fn ct215_only_the_selected_list_requires_ownership() {
    if common::external_frontend::configured().unwrap().is_none() {
        return;
    }
    // The Boolean controls the choice and cannot alias a list cell.
    let case = "ct215_select_shared";
    let src = common::cinch_corpus::source("alloc_fip_bounded", case);
    expect_err(case, src, &["in-place", "argument 1", "shared"]);

    // A nonempty result in ordinary and unboxed sum-result contexts,
    // with an intervening empty result that must release the unused list.
    let blocks = header_blocks("ct215_select_owner");
    assert!(blocks <= 3, "three bounded(1) calls allocated {blocks} blocks");

    // The local handoff must preserve a caller's separate reference.
    let blocks = header_blocks("ct215_select_retained");
    assert!(blocks <= 4, "two inputs and their copies allocated {blocks} blocks");
}

#[test]
fn ct215_guard_failure_keeps_fallback_inputs_live_and_spends_budget() {
    if common::external_frontend::configured().unwrap().is_none() {
        return;
    }
    for (case, diagnostic) in [
        ("ct215_guard_alias", "shared"),
        ("ct215_guard_on_ok", "shared"),
        ("ct215_guard_in_place", "aliased"),
        ("ct215_guard_cost", "above the bound of 1"),
        ("ct215_guard_clause", "aliased"),
        ("ct215_guard_clause_cost", "above the bound of 2"),
    ] {
        let src = common::cinch_corpus::source("alloc_fip_bounded", case);
        expect_err(case, src, &[diagnostic]);
    }

    // Only the guard can fall through. After it succeeds, the selected
    // body can consume the list that the fallback would have returned.
    let blocks = header_blocks("ct215_guard_exclusive");
    assert!(blocks <= 2, "two bounded(1) calls allocated {blocks} blocks");
}

#[test]
fn ct215_selection_needs_a_proven_last_use_at_the_call() {
    if common::external_frontend::configured().unwrap().is_none() {
        return;
    }
    for case in [
        "ct215_choice_live",
        "ct215_choice_computed",
        "ct215_choice_multiple",
        "ct215_choice_tuple",
    ] {
        let src = common::cinch_corpus::source("alloc_fip_bounded", case);
        expect_err(case, src, &["in-place", "shared"]);
    }
}

#[test]
fn ct215_selected_consumers_reuse_the_tail_as_well_as_the_head() {
    if common::external_frontend::configured().unwrap().is_none() {
        return;
    }
    // A one-node list hides a copied tail when the sum-result worker
    // returns the head in registers. Two nodes expose that extra copy.
    for case in [
        "ct215_choice_integer_case",
        "ct215_choice_local",
        "ct215_choice_multiarg",
        "ct215_choice_scrutinee",
    ] {
        let blocks = header_blocks(case);
        assert!(blocks <= 2, "{case}: bounded(2) allocated {blocks} blocks");
    }
}
