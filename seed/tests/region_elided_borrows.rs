//! Slice 2: Region-elided non-consuming borrows (`Ref T`, `Mut T`),
//! call-site auto-borrowing without cell boxing, `Mut -> Ref` reborrowing
//! without `Copy`, NLL escaping cursor views, disjoint `#[repr(value)]`
//! sub-place borrows, and path-sensitive loan liveness (`Live -> Borrowed -> Consumed`).
//!
//! Routed 100% through `common::source_frontend` and `common::drive_with_profile`
//! for full parity testing on both the Rust seed and Stage 3 self-hosted compiler.

mod common;

use cinch::check::StageMode;
use cinch::core::TargetProfile;
use cinch::driver::Mode;
use common::source_frontend::{check_sources, run_source};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

fn make_project_dir(tag: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("cinch_borrows_{tag}_{}_{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create project directory");
    dir
}

fn expect_err(name: &str, src: &str, needles_any: &[&str]) {
    match check_sources(src, "<test>") {
        Ok(_) => panic!("{name}: expected compile error matching one of {needles_any:?}, but checked"),
        Err(e) => {
            let msg = e.to_string();
            assert!(
                needles_any.iter().any(|n| msg.contains(n)),
                "{name}: error {msg:?} did not contain any of {needles_any:?}"
            );
        }
    }
}

fn expect_run(name: &str, src: &str, expected: i32) {
    match run_source(src) {
        Ok(code) => assert_eq!(code, expected, "{name}: expected exit {expected}, got {code}"),
        Err(e) => panic!("{name}: compilation/run failed: {e}"),
    }
}

#[test]
fn explicit_borrow_of_ref_is_not_identity() {
    let source = common::cinch_corpus::source(
        "region_elided_borrows",
        "explicit_borrow_of_ref_is_not_identity",
    );
    expect_err("explicit_borrow_of_ref_is_not_identity", source, &["region escape"]);
}

#[test]
fn explicit_shared_borrow_does_not_consume() {
    let source = common::cinch_corpus::source(
        "region_elided_borrows",
        "explicit_shared_borrow_does_not_consume",
    );
    expect_err("explicit_shared_borrow_does_not_consume", source, &["never used"]);
}

#[test]
fn explicit_shared_borrow_allows_later_consumption() {
    let source = common::cinch_corpus::source(
        "region_elided_borrows",
        "explicit_shared_borrow_allows_later_consumption",
    );
    expect_run("explicit_shared_borrow_allows_later_consumption", source, 7);
}

#[test]
fn borrowing_a_computed_value_preserves_input_consumption() {
    let source = common::cinch_corpus::source(
        "region_elided_borrows",
        "borrowing_a_computed_value_preserves_input_consumption",
    );
    expect_run("borrowing_a_computed_value_preserves_input_consumption", source, 7);
}

#[test]
fn explicit_shared_borrow_conflicts_with_mutable_access() {
    let source = common::cinch_corpus::source(
        "region_elided_borrows",
        "explicit_shared_borrow_conflicts_with_mutable_access",
    );
    expect_err("explicit_shared_borrow_conflicts_with_mutable_access", source, &["conflicting"]);
}

#[test]
fn elided_borrows_desugar_in_params_effects_and_signatures_and_reject_returns_and_data_fields() {
    expect_run(
        "elided-borrows-params-effects-signatures",
        common::cinch_corpus::source("region_elided_borrows", "elided_borrows_desugar_in_params_effects_and_signatures_and_reject_returns_and_data_fields"),
        42,
    );

    // Reject 1-arg `Ref T` in function return position.
    expect_err(
        "elided-ref-in-return",
        common::cinch_corpus::source("region_elided_borrows", "elided_borrows_desugar_in_params_effects_and_signatures_and_reject_returns_and_data_fields_2"),
        &["region-elided", "input parameter", "return"],
    );

    // Reject 1-arg `Mut T` in effectful return position.
    expect_err(
        "elided-mut-in-comp-return",
        common::cinch_corpus::source("region_elided_borrows", "elided_borrows_desugar_in_params_effects_and_signatures_and_reject_returns_and_data_fields_3"),
        &["region-elided", "input parameter", "return"],
    );

    // Reject 1-arg `Ref T` in `data` constructor field.
    expect_err(
        "elided-ref-in-data-field",
        common::cinch_corpus::source("region_elided_borrows", "elided_borrows_desugar_in_params_effects_and_signatures_and_reject_returns_and_data_fields_4"),
        &["region-elided", "data", "Region"],
    );

    // Reject 1-arg `Mut T` in `type` alias RHS.
    expect_err(
        "elided-mut-in-type-alias",
        common::cinch_corpus::source("region_elided_borrows", "elided_borrows_desugar_in_params_effects_and_signatures_and_reject_returns_and_data_fields_5"),
        &["region-elided", "type", "Region"],
    );
}

#[test]
fn linear_do_pipeline_borrows_ref_and_mut_without_handle_rebinding() {
    expect_run(
        "linear-do-pipeline-unboxed-and-boxed",
        common::cinch_corpus::source("region_elided_borrows", "linear_do_pipeline_borrows_ref_and_mut_without_handle_rebinding"),
        52,
    );

    // Negative: a non-`#[direct]` (abortable) effect rejects keeping an unguarded
    // `%1` handle live across an effect call (requiring `#[direct]` or `using`/`bracket`).
    expect_err(
        "non-direct-effect-rejects-live-linear-handle-without-using",
        common::cinch_corpus::source("region_elided_borrows", "linear_do_pipeline_borrows_ref_and_mut_without_handle_rebinding_2"),
        &["multiplicity %1", "aborting"],
    );
}

#[test]
fn mut_reborrows_to_ref_without_copy_dictionary_and_supports_chained_helpers() {
    expect_run(
        "mut-to-ref-reborrow-without-copy",
        common::cinch_corpus::source("region_elided_borrows", "mut_reborrows_to_ref_without_copy_dictionary_and_supports_chained_helpers"),
        42,
    );
}

#[test]
fn escaping_cursor_view_enforces_nll_expiration_and_blocks_premature_consume_or_mut() {
    // Positive NLL: cursor `rows: Rows s` borrows `tx` mutably; after last use of
    // `rows`, the loan on `tx` expires so `exec-tx! tx` and `commit-tx! tx` succeed!
    expect_run(
        "nll-cursor-loan-expires-after-last-use",
        common::cinch_corpus::source("region_elided_borrows", "escaping_cursor_view_enforces_nll_expiration_and_blocks_premature_consume_or_mut"),
        42,
    );

    // Negative: consuming `tx` while `rows: Rows s` is still used afterward!
    expect_err(
        "consume-while-cursor-loan-still-live",
        common::cinch_corpus::source("region_elided_borrows", "escaping_cursor_view_enforces_nll_expiration_and_blocks_premature_consume_or_mut_2"),
        &["cannot consume", "active", "borrow", "live"],
    );

    // Negative: taking another `Mut` borrow on `tx` while `rows: Rows s` is still live!
    expect_err(
        "mut-borrow-while-cursor-loan-still-live",
        common::cinch_corpus::source("region_elided_borrows", "escaping_cursor_view_enforces_nll_expiration_and_blocks_premature_consume_or_mut_3"),
        &["conflicting borrow", "active", "Mut", "live"],
    );
}

#[test]
fn partial_application_retains_loan_and_prevents_use_after_consume() {
    // Positive: partially-applied `g = add-with-tx tx` used BEFORE `commit-tx tx`.
    expect_run(
        "partial-app-borrow-expires-before-consume",
        common::cinch_corpus::source("region_elided_borrows", "partial_application_retains_loan_and_prevents_use_after_consume"),
        42,
    );

    // Negative: consuming `tx` while partially-applied `g` is still called later!
    expect_err(
        "partial-app-consume-while-retained-closure-live",
        common::cinch_corpus::source("region_elided_borrows", "partial_application_retains_loan_and_prevents_use_after_consume_2"),
        &["cannot consume", "active", "borrow", "live"],
    );
}

#[test]
fn borrow_after_consume_and_partial_branch_affine_consume_are_rejected() {
    expect_err(
        "borrow-after-linear-consume",
        common::cinch_corpus::source("region_elided_borrows", "borrow_after_consume_and_partial_branch_affine_consume_are_rejected"),
        &["use of consumed", "already consumed"],
    );

    // Positive: `%aff` resource consumed in one branch and untouched afterward.
    expect_run(
        "affine-partial-branch-unused-afterward",
        common::cinch_corpus::source("region_elided_borrows", "borrow_after_consume_and_partial_branch_affine_consume_are_rejected_2"),
        42,
    );

    // Negative: `%aff` resource consumed in one branch and then borrowed after the join!
    expect_err(
        "affine-partial-branch-then-borrow",
        common::cinch_corpus::source("region_elided_borrows", "borrow_after_consume_and_partial_branch_affine_consume_are_rejected_3"),
        &["potentially consumed", "possibly-consumed", "consumed in a branch"],
    );
}

#[test]
fn same_call_aliasing_rejects_mut_overlap_and_allows_shared_ref_aliasing() {
    // Positive: two shared `Ref` borrows of the same `%1` resource in one call!
    expect_run(
        "same-call-shared-ref-aliasing",
        common::cinch_corpus::source("region_elided_borrows", "same_call_aliasing_rejects_mut_overlap_and_allows_shared_ref_aliasing"),
        42,
    );

    // Negative: `Mut` + `Mut` aliasing in one call.
    expect_err(
        "same-call-mut-mut-aliasing",
        common::cinch_corpus::source("region_elided_borrows", "same_call_aliasing_rejects_mut_overlap_and_allows_shared_ref_aliasing_2"),
        &["conflicting arguments", "exclusively", "Mut"],
    );

    // Negative: `Ref` + `Mut` aliasing in one call.
    expect_err(
        "same-call-ref-mut-aliasing",
        common::cinch_corpus::source("region_elided_borrows", "same_call_aliasing_rejects_mut_overlap_and_allows_shared_ref_aliasing_3"),
        &["conflicting arguments", "exclusively", "Mut"],
    );

    // Negative: `Consume` + `Ref` aliasing in one call.
    expect_err(
        "same-call-consume-and-ref-aliasing",
        common::cinch_corpus::source("region_elided_borrows", "same_call_aliasing_rejects_mut_overlap_and_allows_shared_ref_aliasing_4"),
        &["conflicting arguments", "consumed", "multiplicity"],
    );
}

#[test]
fn repr_value_disjoint_subplace_borrows_and_in_place_mutation() {
    expect_run(
        "repr-value-disjoint-subplace-swap",
        common::cinch_corpus::source("region_elided_borrows", "repr_value_disjoint_subplace_borrows_and_in_place_mutation"),
        42,
    );

    // Negative: overlapping sub-places `p.a` and `p.a` in `swap-cells!`.
    expect_err(
        "repr-value-overlapping-same-subplace",
        common::cinch_corpus::source("region_elided_borrows", "repr_value_disjoint_subplace_borrows_and_in_place_mutation_2"),
        &["conflicting arguments", "p.a"],
    );

    // Negative: overlapping parent `p` and child `p.a`.
    expect_err(
        "repr-value-overlapping-parent-and-child",
        common::cinch_corpus::source("region_elided_borrows", "repr_value_disjoint_subplace_borrows_and_in_place_mutation_3"),
        &["conflicting borrow", "conflicting arguments", "exclusively"],
    );
}

#[test]
fn shared_many_auto_mut_linear_refset_task_mut_and_region_escape_are_rejected() {
    // Reject auto-borrowing a `%many` local as `Mut Int`.
    expect_err(
        "shared-many-auto-borrow-mut",
        common::cinch_corpus::source("region_elided_borrows", "shared_many_auto_mut_linear_refset_task_mut_and_region_escape_are_rejected"),
        &["cannot auto-borrow shared", "%many", "Mut"],
    );

    // Reject overwriting a `%1` resource through `refSet`.
    expect_err(
        "refset-overwrite-linear-resource",
        common::cinch_corpus::source("region_elided_borrows", "shared_many_auto_mut_linear_refset_task_mut_and_region_escape_are_rejected_2"),
        &["cannot overwrite linear or affine", "refSet"],
    );

    // Reject auto-borrowing a local into a caller signature region `r`.
    expect_err(
        "auto-borrow-caller-region-escape",
        common::cinch_corpus::source("region_elided_borrows", "shared_many_auto_mut_linear_refset_task_mut_and_region_escape_are_rejected_3"),
        &["region escape", "outlive"],
    );

    // Reject capturing a linear resource by borrow in a multi-shot closure.
    expect_err(
        "linear-borrow-in-escaping-closure",
        common::cinch_corpus::source("region_elided_borrows", "shared_many_auto_mut_linear_refset_task_mut_and_region_escape_are_rejected_4"),
        &["escaping or multi-shot closure", "multiplicity", "capture"],
    );
}

#[test]
fn cross_module_borrows_preserve_abi_with_zero_heap_alloc_and_zero_rc_traffic() {
    let dir = make_project_dir("cross-mod-borrows");
    std::fs::write(
        dir.join("txlib.cinch"),
        common::cinch_corpus::source("region_elided_borrows", "cross_module_borrows_preserve_abi_with_zero_heap_alloc_and_zero_rc_traffic"),
    )
    .unwrap();
    std::fs::write(
        dir.join("Main.cinch"),
        common::cinch_corpus::source("region_elided_borrows", "cross_module_borrows_preserve_abi_with_zero_heap_alloc_and_zero_rc_traffic_2"),
    )
    .unwrap();

    let run_code = common::drive_with_profile(
        Mode::Run,
        StageMode::Refresh,
        &dir,
        "Main.cinch",
        None,
        &TargetProfile::native(),
    )
    .expect("cross-mod-borrows-run");
    assert_eq!(run_code, 42);

    let ir_path = dir.join("program.ll");
    let ir_code = common::drive_with_profile(
        Mode::EmitIr,
        StageMode::Refresh,
        &dir,
        "Main.cinch",
        Some(ir_path.clone()),
        &TargetProfile::native(),
    )
    .expect("cross-mod-borrows-ir");
    assert_eq!(ir_code, 0);
    let ir = std::fs::read_to_string(&ir_path).expect("read program.ll");
    common::cleanup(&dir);

    let mut user_ir = String::new();
    let mut in_user_fn = false;
    for line in ir.lines() {
        if line.starts_with("define ") {
            in_user_fn = (line.contains("txlib.") || line.contains("Main.pipeline") || line.contains("Main.main.lam0\"("))
                && !line.contains(".app\"(");
        }
        if in_user_fn {
            user_ir.push_str(line);
            user_ir.push('\n');
            if line == "}" {
                in_user_fn = false;
            }
        }
    }
    assert!(
        !user_ir.is_empty(),
        "expected IR definitions for txlib.* / Main.*:\n{ir}"
    );
    assert!(
        !user_ir.contains("@cinch_alloc"),
        "cross-module Ref/Mut borrows in pipeline must emit zero heap allocations:\n{user_ir}"
    );
    assert!(
        !user_ir.contains("@cinch_dup(")
            && !user_ir.contains("@cinch.rc.dup")
            && !user_ir.contains("@cinch.typed.rc.dup")
            && !user_ir.contains("@cinch_drop(")
            && !user_ir.contains("@cinch.rc.drop")
            && !user_ir.contains("@cinch.typed.rc.drop"),
        "cross-module Ref/Mut borrows on %1 Tx must emit zero dup/drop traffic:\n{user_ir}"
    );
}
