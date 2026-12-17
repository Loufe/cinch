//! The task capture rule (concurrency specification, section 3) for every
//! way a task body reaches another task: a lambda or a thunk written at the
//! crossing, a closure nested inside a task body, a computation built
//! elsewhere and passed as a value, a forwarder whose parameter carries a
//! `Concurrent` row (surface syntax v2 section 7.5), nested forwarders, a
//! thunk stored in a tuple, a partial application, the children of
//! `with-background`, `timeout` and `race`, and the result of a definition
//! whose result type carries a `Concurrent` computation. Every refusal has a
//! variant capturing only shareable values that checks.

mod common;

use common::source_frontend::check_sources;
use std::process::Command;

fn refused(name: &str, src: &str, needle: &str) {
    match check_sources(src, name) {
        Ok(()) => panic!("{name}: expected an error containing {needle:?}, but the program checked"),
        Err(message) => assert!(message.contains(needle), "{name}: error {message:?} does not contain {needle:?}"),
    }
}

fn checks(name: &str, src: &str) {
    if let Err(message) = check_sources(src, name) {
        panic!("{name}: expected the program to check, got {message}");
    }
}

const SHARE: &str = "without shareable evidence";

macro_rules! counterexample {
    ($file:literal) => {
        include_str!(concat!("../../compiler/programs/task-capture-counterexamples/", $file))
    };
}

#[test]
fn counterexample_programs_refuse_mutable_captures_and_admit_shareable_ones() {
    let pairs: [(&str, &str, &str, &str); 7] = [
        ("direct-mutable-capture", counterexample!("direct-mutable-capture.cinch"),
         "literal-safe", counterexample!("literal-safe.cinch")),
        ("opaque-mutable-capture", counterexample!("opaque-mutable-capture.cinch"),
         "literal-safe", counterexample!("literal-safe.cinch")),
        ("wrapped-mutable-capture", counterexample!("wrapped-mutable-capture.cinch"),
         "wrapper-safe", counterexample!("wrapper-safe.cinch")),
        ("computation-forwarder-mutable-capture", counterexample!("computation-forwarder-mutable-capture.cinch"),
         "computation-forwarder-safe", counterexample!("computation-forwarder-safe.cinch")),
        ("function-forwarder-mutable-capture", counterexample!("function-forwarder-mutable-capture.cinch"),
         "function-forwarder-safe", counterexample!("function-forwarder-safe.cinch")),
        ("nested-forwarder-mutable-capture", counterexample!("nested-forwarder-mutable-capture.cinch"),
         "nested-forwarder-safe", counterexample!("nested-forwarder-safe.cinch")),
        ("tuple-thunk-mutable-capture", counterexample!("tuple-thunk-mutable-capture.cinch"),
         "tuple-thunk-safe", counterexample!("tuple-thunk-safe.cinch")),
    ];
    for (bad_name, bad, safe_name, safe) in pairs {
        refused(bad_name, bad, SHARE);
        checks(safe_name, safe);
    }
    refused("partial-application-mutable-capture", counterexample!("partial-application-mutable-capture.cinch"), SHARE);
    checks("partial-application-safe", counterexample!("partial-application-safe.cinch"));
}

#[test]
fn builtin_children_check_their_captures() {
    refused("timeout", timeout_src(), SHARE);
    checks("timeout-safe", timeout_safe_src());
    refused("race", race_src(), SHARE);
    checks("race-safe", race_safe_src());
    refused("with-background", background_src(), SHARE);
    checks("with-background-safe", background_safe_src());
    refused("first-class-timeout", common::cinch_corpus::source("task_capture", "builtin_children_check_their_captures"), "timeout must be applied directly");
}

#[test]
fn closures_and_scopes_nested_in_a_task_body_carry_their_captures() {
    refused("nested-lambda", nestedlam_src(), SHARE);
    checks("nested-lambda-safe", nestedlam_safe_src());
    refused("nested-scope", nestedscope_src(), SHARE);
    checks("nested-scope-safe", nestedscope_safe_src());
}

#[test]
fn a_computation_built_elsewhere_crosses_with_its_captures() {
    refused("thunk-local", thunkvar_src(), SHARE);
    checks("thunk-local-safe", thunkvar_safe_src());
}

#[test]
fn a_forwarder_carries_its_obligation_in_a_concurrent_row() {
    // A closed row says nothing about what the callback captured.
    refused("closed-row-forwarder", closedrow_src(), "a forwarded task body needs a `Concurrent` row");
    // As a value the forwarder would carry its parameter past the call
    // that checks it.
    refused("partially-applied-forwarder", fwdpartial_src(), "must be fully applied");
}

#[test]
fn a_concurrent_result_is_checked_where_it_is_built() {
    refused("concurrent-result-capturing-bytes", result2_bad_src(), SHARE);
    checks("concurrent-result", result2_src());
    refused("plain-result", result2_plain_src(), "its captures are not known here");
    checks("concurrent-result-list", result_list_src());
    refused("plain-result-list", result_list_bad_src(), "its captures are not known here");
}

fn timeout_src() -> &'static str { common::cinch_corpus::source("task_capture", "timeout") }

fn timeout_safe_src() -> &'static str { common::cinch_corpus::source("task_capture", "timeout_safe") }

fn race_src() -> &'static str { common::cinch_corpus::source("task_capture", "race") }

fn race_safe_src() -> &'static str { common::cinch_corpus::source("task_capture", "race_safe") }

fn background_src() -> &'static str { common::cinch_corpus::source("task_capture", "background") }

fn background_safe_src() -> &'static str { common::cinch_corpus::source("task_capture", "background_safe") }

fn nestedlam_src() -> &'static str { common::cinch_corpus::source("task_capture", "nestedlam") }

fn nestedlam_safe_src() -> &'static str { common::cinch_corpus::source("task_capture", "nestedlam_safe") }

fn nestedscope_src() -> &'static str { common::cinch_corpus::source("task_capture", "nestedscope") }

fn nestedscope_safe_src() -> &'static str { common::cinch_corpus::source("task_capture", "nestedscope_safe") }

fn thunkvar_src() -> &'static str { common::cinch_corpus::source("task_capture", "thunkvar") }

fn thunkvar_safe_src() -> &'static str { common::cinch_corpus::source("task_capture", "thunkvar_safe") }

fn closedrow_src() -> &'static str { common::cinch_corpus::source("task_capture", "closedrow") }

fn fwdpartial_src() -> &'static str { common::cinch_corpus::source("task_capture", "fwdpartial") }

fn result2_src() -> &'static str { common::cinch_corpus::source("task_capture", "result2") }

fn result2_bad_src() -> &'static str { common::cinch_corpus::source("task_capture", "result2_bad") }

fn result2_plain_src() -> &'static str { common::cinch_corpus::source("task_capture", "result2_plain") }

fn result_list_src() -> &'static str { common::cinch_corpus::source("task_capture", "result_list") }

fn result_list_bad_src() -> &'static str { common::cinch_corpus::source("task_capture", "result_list_bad") }

/// An intermediate `let` whose value is an opaque call (a method, a
/// primitive) does not hide what the builder returns: the local is judged
/// by its own type at the capture check, so a shareable builder checks.
#[test]
fn an_opaque_let_in_a_concurrent_result_builder_is_judged_by_its_type() {
    checks(
        "opaque-let-arithmetic",
        common::cinch_corpus::source("task_capture", "an_opaque_let_in_a_concurrent_result_builder_is_judged_by_its_type"),
    );
    checks(
        "opaque-let-nested",
        common::cinch_corpus::source("task_capture", "an_opaque_let_in_a_concurrent_result_builder_is_judged_by_its_type_2"),
    );
    // The same shape capturing a `Bytes` still refuses: the local's type
    // carries the buffer, whatever its construction.
    refused(
        "opaque-let-bytes",
        common::cinch_corpus::source("task_capture", "an_opaque_let_in_a_concurrent_result_builder_is_judged_by_its_type_3"),
        SHARE,
    );
}

/// `$` is juxtaposition, so `f a $ b` is one application of `f` to two
/// arguments. A `Concurrent` position is then a full application, not a
/// partial one, and the prelude's own combinators are usable at the call.
#[test]
fn dollar_application_reaches_a_concurrent_position() {
    refused(
        "dollar-concurrent-capture",
        common::cinch_corpus::source("task_capture", "dollar_application_reaches_a_concurrent_position"),
        SHARE,
    );
    checks(
        "dollar-concurrent-safe",
        common::cinch_corpus::source("task_capture", "dollar_application_reaches_a_concurrent_position_2"),
    );
    refused(
        "dollar-prelude-forwarder",
        common::cinch_corpus::source("task_capture", "dollar_application_reaches_a_concurrent_position_3"),
        SHARE,
    );
}

/// A `%1` value of type-parameter type moves into the closure the callee
/// builds and runs once, exactly as it does through a direct `spawn`
/// (D77). A shared use of it still refuses.
#[test]
fn a_one_shot_concurrent_position_transfers_a_linear_capture() {
    checks(
        "linear-transfer-through-spawn",
        common::cinch_corpus::source("task_capture", "a_one_shot_concurrent_position_transfers_a_linear_capture"),
    );
    refused(
        "linear-shared-through-spawn",
        common::cinch_corpus::source("task_capture", "a_one_shot_concurrent_position_transfers_a_linear_capture_2"),
        SHARE,
    );
    refused(
        "linear-twice-through-prelude-forwarder",
        common::cinch_corpus::source("task_capture", "a_one_shot_concurrent_position_transfers_a_linear_capture_3"),
        "must be used exactly once",
    );
}

/// Only a `%1` `Concurrent` position may receive a moved capture. A
/// `%many` parameter lets the callee run the closure any number of times,
/// so a `%1` value stays under the `Share` rule there; a shareable
/// capture is still fine.
#[test]
fn a_many_shot_concurrent_position_does_not_admit_a_transfer() {
    refused(
        "many-shot-linear-capture",
        common::cinch_corpus::source("task_capture", "a_many_shot_concurrent_position_does_not_admit_a_transfer"),
        SHARE,
    );
    checks(
        "many-shot-shareable-capture",
        common::cinch_corpus::source("task_capture", "a_many_shot_concurrent_position_does_not_admit_a_transfer_2"),
    );
}

/// A `%1` `Concurrent` parameter is a transfer position only when the
/// definition uses it exactly once in a form that preserves the promise.
/// Laundering it through a `%many` position, a tuple field or a partial
/// application would run the caller's capture zero or many times.
#[test]
fn a_forwarder_that_launders_its_parameter_is_not_a_transfer_position() {
    fn consume_src() -> &'static str { common::cinch_corpus::source("task_capture", "consume") }
    // Through a `%many` position.
    refused(
        "launder-through-many",
        &common::cinch_corpus::fill(&common::cinch_corpus::source("task_capture", "consume_5"), &[("_n_CONSUME", &(consume_src()).to_string())]),
        SHARE,
    );
    // Through a tuple field.
    refused(
        "launder-through-tuple",
        &common::cinch_corpus::fill(&common::cinch_corpus::source("task_capture", "consume_6"), &[("_n_CONSUME", &(consume_src()).to_string())]),
        SHARE,
    );
    // Through a partial application.
    refused(
        "launder-through-partial-application",
        &common::cinch_corpus::fill(&common::cinch_corpus::source("task_capture", "consume_7"), &[("_n_CONSUME", &(consume_src()).to_string())]),
        SHARE,
    );
    // A forwarder that only passes the computation to `spawn` preserves it,
    // so the caller may move a capture in.
    checks(
        "forwarder-that-spawns-preserves",
        &common::cinch_corpus::fill(&common::cinch_corpus::source("task_capture", "consume_8"), &[("_n_CONSUME", &(consume_src()).to_string())]),
    );
}

/// A task builtin runs its computation once, but that is not proof the
/// parameter is *forced* once inside it. A `%1` capture laundered through a
/// `%many` position inside a spawned task or a blocking offload must still
/// refuse; a direct computation argument (`spawn s f`) stays accepted.
#[test]
fn a_task_body_that_launders_its_capture_is_refused() {
    fn consume_src() -> &'static str { common::cinch_corpus::source("task_capture", "consume_2") }
    fn both_src() -> &'static str { common::cinch_corpus::source("task_capture", "both") }
    refused(
        "spawned-task-launders",
        &common::cinch_corpus::fill(&common::cinch_corpus::source("task_capture", "both_2"), &[("_n_CONSUME", &(consume_src()).to_string()), ("_n_BOTH", &(both_src()).to_string())]),
        SHARE,
    );
    refused(
        "blocking-offload-launders",
        &common::cinch_corpus::fill(&common::cinch_corpus::source("task_capture", "both_3"), &[("_n_CONSUME", &(consume_src()).to_string()), ("_n_BOTH", &(both_src()).to_string())]),
        SHARE,
    );
    // A task that receives the computation directly forces it once.
    checks(
        "direct-computation-argument",
        &common::cinch_corpus::fill(&common::cinch_corpus::source("task_capture", "both_4"), &[("_n_CONSUME", &(consume_src()).to_string())]),
    );
}

/// A `%1` computation parameter grants the one-shot promise only when the
/// definition hands it to a *saturated* task position. A partial application
/// yields a closure that re-runs the callee, and a `case` on a function value
/// aliases it rather than forcing it, so neither preserves the promise.
#[test]
fn a_partial_application_or_function_alias_does_not_preserve_the_promise() {
    fn consume_src() -> &'static str { common::cinch_corpus::source("task_capture", "consume_3") }
    // A partial application of a `%1` helper: `h 1 + h 2` forces twice.
    refused(
        "partial-application-position",
        &common::cinch_corpus::fill(&common::cinch_corpus::source("task_capture", "consume_9"), &[("_n_CONSUME", &(consume_src()).to_string())]),
        SHARE,
    );
    // A `case` on a function value aliases it; `g () + g ()` runs twice.
    refused(
        "function-valued-case-alias",
        &common::cinch_corpus::fill(&common::cinch_corpus::source("task_capture", "consume_10"), &[("_n_CONSUME", &(consume_src()).to_string())]),
        SHARE,
    );
}

/// A `%1` capture moves through the shipped prelude forwarders, whose own
/// bodies pass their computation to a task builtin. The `timeout` chain is
/// the deepest: `timeout` forces `run-timeout`, which spawns its worker.
/// Both must stay accepted, and their laundering counterparts refused.
#[test]
fn prelude_forwarders_accept_a_moved_capture() {
    checks(
        "par-both-scope",
        common::cinch_corpus::source("task_capture", "prelude_forwarders_accept_a_moved_capture"),
    );
    checks(
        "clock-timeout",
        common::cinch_corpus::source("task_capture", "prelude_forwarders_accept_a_moved_capture_2"),
    );
    // The same shapes with a shared buffer stay refused.
    refused(
        "par-both-scope-shared",
        common::cinch_corpus::source("task_capture", "prelude_forwarders_accept_a_moved_capture_3"),
        SHARE,
    );
    refused(
        "clock-timeout-shared",
        common::cinch_corpus::source("task_capture", "prelude_forwarders_accept_a_moved_capture_4"),
        SHARE,
    );
}

/// A definition's `%1` computation parameter is a transfer position only
/// when its own body uses it exactly once without laundering the promise.
/// The verdict must not depend on declaration order (a forward reference is
/// not optimistically trusted) and must resolve a callee by identity, not by
/// spelling (a local binding shadows a top-level name).
#[test]
fn a_forwarder_verdict_is_order_independent_and_shadowing_is_refused() {
    fn consume_src() -> &'static str { common::cinch_corpus::source("task_capture", "consume_4") }
    fn header_src() -> &'static str { common::cinch_corpus::source("task_capture", "header") }
    // The laundering callee sorts *after* the forwarder (a forward
    // reference) and *before* it: both refuse.
    for (name, callee_name) in [("forward-reference", "zzz"), ("backward-reference", "aaa")] {
        refused(
            name,
            &common::cinch_corpus::fill(&common::cinch_corpus::source("task_capture", "header_2"), &[("_n_CONSUME", &(consume_src()).to_string()), ("_n_HEADER", &(header_src()).to_string()), ("_n_callee_name", &(callee_name).to_string())]),
            SHARE,
        );
    }
    // A local lambda shadows the top-level `keep`; the forwarder's own body
    // forces its parameter twice, so it does not preserve the promise.
    refused(
        "shadowed-top-level-name",
        &common::cinch_corpus::fill(&common::cinch_corpus::source("task_capture", "header_3"), &[("_n_CONSUME", &(consume_src()).to_string()), ("_n_HEADER", &(header_src()).to_string())]),
        SHARE,
    );
    // A local named like the `spawn` builtin does not grant task authority.
    refused(
        "shadowed-builtin-name",
        &common::cinch_corpus::fill(&common::cinch_corpus::source("task_capture", "header_4"), &[("_n_CONSUME", &(consume_src()).to_string()), ("_n_HEADER", &(header_src()).to_string())]),
        SHARE,
    );
}

/// A `%1` value of type-parameter type also moves through a prelude
/// forwarder's `Concurrent` position: it is used exactly once there, so
/// the move transfers.
#[test]
fn a_linear_type_parameter_moves_through_a_prelude_forwarder() {
    checks(
        "linear-type-parameter-forwarded",
        common::cinch_corpus::source("task_capture", "a_linear_type_parameter_moves_through_a_prelude_forwarder"),
    );
}

/// `run-blocking` and `run-blocking-with-cancel` run their computation on a
/// thread of its own, joined before the call returns. A `%1` buffer may
/// move into the closure written there; a shared buffer, or a computation
/// built elsewhere, must be shareable.
#[test]
fn blocking_offload_checks_its_captures() {
    refused(
        "run-blocking-shared-bytes",
        common::cinch_corpus::source("task_capture", "blocking_offload_checks_its_captures"),
        SHARE,
    );
    checks(
        "run-blocking-linear-bytes",
        common::cinch_corpus::source("task_capture", "blocking_offload_checks_its_captures_2"),
    );
    checks(
        "run-blocking-shareable",
        common::cinch_corpus::source("task_capture", "blocking_offload_checks_its_captures_3"),
    );
    refused(
        "run-blocking-with-cancel-shared-bytes",
        common::cinch_corpus::source("task_capture", "blocking_offload_checks_its_captures_4"),
        SHARE,
    );
    checks(
        "run-blocking-with-cancel-linear-bytes",
        common::cinch_corpus::source("task_capture", "blocking_offload_checks_its_captures_5"),
    );
}

/// A forwarder that takes the scope it spawns into (`fork scope body`)
/// runs its callback under that scope, so a capture of a region that
/// predates the scope crosses exactly as it does through a direct
/// `spawn`. A `Mut` capture still refuses in both shapes.
#[test]
fn a_forwarded_callback_runs_under_the_scope_it_is_given() {
    fn fork_src() -> &'static str { common::cinch_corpus::source("task_capture", "fork") }
    // `Ref` of a caller region, through the forwarder and through `spawn`:
    // both accept, so the forwarder is not stricter than the builtin.
    let reference = common::cinch_corpus::source("task_capture", "fork_src");
    checks("forwarded-ref-capture", &format!("{FORK}{reference}", FORK = fork_src()));
    let direct = reference.replace("fork s (Ok (copyOut b))", "spawn s (\\() -> Ok (copyOut b))");
    checks("direct-ref-capture", &format!("{FORK}{direct}", FORK = fork_src()));
    // `Mut` refuses through both: the exclusive borrow never crosses.
    let exclusive = common::cinch_corpus::source("task_capture", "fork_src_2");
    refused(
        "forwarded-mut-capture",
        &format!("{FORK}{exclusive}", FORK = fork_src()),
        "exclusive `Mut` borrow cannot cross a task boundary",
    );
}

/// The `Concurrent`-result and forwarder checks are what a caller relies
/// on across a module boundary. A checked module's equations are released
/// once its bodies are done, so the arity must survive that: the CLI must
/// accept the same programs in-memory checking accepts.
#[test]
fn cross_module_concurrent_uses_check_under_the_cli() {
    let dir = tempfile::tempdir().expect("project dir");
    let write = |name: &str, text: &str| {
        std::fs::write(dir.path().join(name), text).expect("write source");
    };
    write(
        "Lib.cinch",
        common::cinch_corpus::source("task_capture", "cross_module_concurrent_uses_check_under_the_cli"),
    );
    write(
        "Main.cinch",
        common::cinch_corpus::source("task_capture", "cross_module_concurrent_uses_check_under_the_cli_2"),
    );
    let caches = tempfile::tempdir().expect("cache dir");
    let output = Command::new(env!("CARGO_BIN_EXE_cinch"))
        .current_dir(dir.path())
        .args(["check", "Main.cinch"])
        .env_remove("CINCH_BASE")
        .env_remove("CINCH_STDLIB")
        .env("CINCH_NO_QUERY_CACHE", "1")
        .env("CINCH_SHARED_CACHE", caches.path().join("shared"))
        .env("CINCH_STORE", caches.path().join("store"))
        .output()
        .expect("run cinch");
    assert_eq!(
        output.status.code(),
        Some(0),
        "cross-module `Concurrent` use must check: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    // The same program with a `Bytes` capture still refuses at the call,
    // so the acceptance is not vacuous.
    write(
        "Main.cinch",
        common::cinch_corpus::source("task_capture", "cross_module_concurrent_uses_check_under_the_cli_3"),
    );
    let refused = Command::new(env!("CARGO_BIN_EXE_cinch"))
        .current_dir(dir.path())
        .args(["check", "Main.cinch"])
        .env_remove("CINCH_BASE")
        .env_remove("CINCH_STDLIB")
        .env("CINCH_NO_QUERY_CACHE", "1")
        .env("CINCH_SHARED_CACHE", caches.path().join("shared2"))
        .env("CINCH_STORE", caches.path().join("store2"))
        .output()
        .expect("run cinch");
    assert_ne!(refused.status.code(), Some(0), "a `Bytes` capture must still refuse");
}

#[test]
fn share_given_is_admitted_and_copy_given_is_rejected_for_task_capture() {
    checks(
        "share-given-task-capture",
        common::cinch_corpus::source("task_capture", "share_given_is_admitted_and_copy_given_is_rejected_for_task_capture"),
    );
    refused(
        "copy-given-task-capture-rejected",
        common::cinch_corpus::source("task_capture", "share_given_is_admitted_and_copy_given_is_rejected_for_task_capture_2"),
        SHARE,
    );
}

#[test]
fn affine_and_timeout_oneshot_capture_rules() {
    checks(
        "affine-spawn-transfer",
        common::cinch_corpus::source("task_capture", "affine_and_timeout_oneshot_capture_rules"),
    );
    checks(
        "linear-timeout-oneshot",
        common::cinch_corpus::source("task_capture", "affine_and_timeout_oneshot_capture_rules_2"),
    );
    checks(
        "affine-timeout-oneshot",
        common::cinch_corpus::source("task_capture", "affine_and_timeout_oneshot_capture_rules_3"),
    );
    refused(
        "linear-in-affine-forwarder-rejected",
        common::cinch_corpus::source("task_capture", "affine_and_timeout_oneshot_capture_rules_4"),
        "",
    );
}

#[test]
fn mut_borrow_inside_composite_types_is_rejected() {
    refused(
        "mut-inside-option-rejected",
        common::cinch_corpus::source("task_capture", "mut_borrow_inside_composite_types_is_rejected"),
        "Mut",
    );
    refused(
        "mut-inside-tuple-rejected",
        common::cinch_corpus::source("task_capture", "mut_borrow_inside_composite_types_is_rejected_2"),
        "Mut",
    );
}

#[test]
fn row_parameterized_adt_captures_are_checked() {
    refused(
        "row-param-adt-nonshareable-rejected",
        common::cinch_corpus::source("task_capture", "row_parameterized_adt_captures_are_checked"),
        SHARE,
    );
    checks(
        "row-param-adt-shareable-accepted",
        common::cinch_corpus::source("task_capture", "row_parameterized_adt_captures_are_checked_2"),
    );
}

#[test]
fn recursive_cycle_concurrent_forwarder_does_not_grant_oneshot_transfer() {
    refused(
        "recursive-cycle-forwarder-rejected",
        common::cinch_corpus::source("task_capture", "recursive_cycle_concurrent_forwarder_does_not_grant_oneshot_transfer"),
        "",
    );
}
