//! Slice 6: paired `try ... catch`, multi-error row discharge, partial arm
//! re-bubbling, and cleanup ordering before catch arms.

mod common;

use common::source_frontend::check_sources;
use std::process::Command;

fn expect_err(name: &str, src: &str, needles_any: &[&str]) {
    match check_sources(src, name) {
        Ok(()) => panic!("{name}: expected a compile error matching one of {needles_any:?}, but checked"),
        Err(e) => assert!(
            needles_any.iter().any(|n| e.contains(n)),
            "{name}: error {e:?} did not contain any of {needles_any:?}"
        ),
    }
}

fn run_program(tag: &str, source: &str) -> i32 {
    let dir = common::project(tag, &[("Main.cinch", source)]);
    let exe = common::build(&dir, "Main.cinch", "prog").expect("build try/catch program");
    let out = Command::new(&exe)
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_RC_DEBUG", "1")
        .output()
        .expect("run try/catch program");
    assert!(
        out.status.success() || out.status.code().is_some(),
        "program did not return an exit code"
    );
    out.status.code().expect("exit code")
}

#[test]
fn try_catch_dispatches_multiple_error_types_and_annotated_binders() {
    let source = common::cinch_corpus::source(
        "try_catch",
        "try_catch_dispatches_multiple_error_types_and_annotated_binders",
    );
    assert_eq!(run_program("try-catch-multi-error", source), 60);
}

#[test]
fn try_catch_partial_arms_keep_unmatched_throw() {
    let source = common::cinch_corpus::source("try_catch", "try_catch_partial_arms_keep_unmatched_throw");
    assert_eq!(run_program("try-catch-partial", source), 9);
}

#[test]
fn try_catch_runs_using_cleanup_before_catch_and_handles_inline_layout() {
    let source = common::cinch_corpus::source(
        "try_catch",
        "try_catch_runs_using_cleanup_before_catch_and_handles_inline_layout",
    );
    assert_eq!(run_program("try-catch-cleanup", source), 16);
}

#[test]
fn try_catch_rejects_untagged_binder_arm() {
    let source = common::cinch_corpus::source("try_catch", "try_catch_rejects_untagged_binder_arm");
    expect_err(
        "try-catch-untagged-binder",
        source,
        &["catch arm binder", "error type annotation"],
    );
}

#[test]
fn try_catch_binds_throw_site_without_importing_empty_trace() {
    let source = common::cinch_corpus::source(
        "try_catch",
        "try_catch_binds_throw_site_without_importing_empty_trace",
    );
    assert_eq!(run_program("try-catch-trace-binder", source), 7);
}

#[test]
fn distinct_sites_in_one_function_select_their_own_coordinates() {
    let source = common::cinch_corpus::source(
        "try_catch",
        "distinct_sites_in_one_function_select_their_own_coordinates",
    );
    assert_eq!(run_program("try-catch-distinct-sites", source), 5);
}

#[test]
fn partial_catch_keeps_the_origin_and_callers_in_unwind_order() {
    let source = common::cinch_corpus::source(
        "try_catch",
        "partial_catch_keeps_the_origin_and_callers_in_unwind_order",
    );
    assert_eq!(run_program("try-catch-forward-trace", source), 9);
}

#[test]
fn mutual_recursion_folds_complete_cycles_across_a_partial_catch() {
    let source = common::cinch_corpus::source(
        "try_catch",
        "mutual_recursion_folds_complete_cycles_across_a_partial_catch",
    );
    assert_eq!(run_program("try-catch-recursive", source), 7);
}

#[test]
fn trace_and_redact_attributes_are_accepted() {
    let source = common::cinch_corpus::source("try_catch", "trace_and_redact_attributes_are_accepted");
    assert_eq!(run_program("try-catch-trace-redact-attrs", source), 0);
}

#[test]
fn throwable_class_has_default_instance() {
    let source = common::cinch_corpus::source("try_catch", "throwable_class_has_default_instance");
    assert_eq!(run_program("try-catch-throwable-default", source), 0);
}

#[test]
fn throw_checks_the_payload_of_a_constrained_operation() {
    check_sources(
        common::cinch_corpus::source("try_catch", "throw_checks_the_payload_of_a_constrained_operation"),
        "throw-many",
    )
    .expect("ordinary payload");
    expect_err(
        "throw-linear",
        common::cinch_corpus::source(
            "try_catch",
            "throw_checks_the_payload_of_a_constrained_operation_2",
        ),
        &["throw requires a %many value type"],
    );
    expect_err(
        "throw-affine",
        common::cinch_corpus::source(
            "try_catch",
            "throw_checks_the_payload_of_a_constrained_operation_3",
        ),
        &["throw requires a %many value type"],
    );
}

#[test]
fn try_throw_forwards_the_error_dictionary() {
    let source = common::cinch_corpus::source("try_catch", "try_throw_forwards_the_error_dictionary");
    assert_eq!(run_program("try-throw-evidence", source), 7);
}

#[test]
fn metadata_is_cold_and_keeps_the_original_abort() {
    let source = common::cinch_corpus::source("try_catch", "metadata_is_cold_and_keeps_the_original_abort");
    let dir = common::project("cold-metadata", &[("Main.cinch", source)]);
    let exe = common::build(&dir, "Main.cinch", "prog").expect("build cold metadata");
    let out = Command::new(exe)
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_RC_DEBUG", "1")
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(14),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stderr).contains("leaked=0"));
    let ir = std::fs::read_to_string(dir.join("prog.ll")).expect("read emitted IR");
    let mut calls = 0;
    for unit in ir.split("\ndefine ").skip(1) {
        let Some((header, body)) = unit.split_once('\n') else {
            continue;
        };
        if !header.contains("operation") {
            continue;
        }
        let mut guard = false;
        let mut abort_label = None;
        let mut in_abort = false;
        for line in body.lines().take_while(|line| !line.starts_with('}')) {
            let line = line.trim();
            if let Some(label) = line.strip_suffix(':') {
                in_abort = abort_label == Some(label);
            } else if line.contains("call ") {
                if line.contains("cinch_ev_begin_attachment") || line.contains("evBeginAttachment") {
                    guard = true;
                } else if line.contains("recipe") {
                    calls += 1;
                    assert!(in_abort, "metadata outside abort guard: {line}");
                }
            } else if guard && line.starts_with("br i1 ") {
                abort_label = line
                    .split_once("label %")
                    .and_then(|(_, s)| s.split_once(','))
                    .map(|(l, _)| l);
                guard = false;
            }
        }
    }
    assert_ne!(calls, 0, "expected the non-inlined metadata builder");
    assert_no_metadata_work_on_success(&dir);
    common::cleanup(&dir);
}

// The successful arm returns a literal. After promotion of stack slots,
// only the input predicate, branch and return should execute. Checking the
// guard around recipe alone would miss eager dictionary or closure setup.
fn assert_no_metadata_work_on_success(dir: &std::path::Path) {
    let output = Command::new(std::env::var_os("CINCH_CLANG").unwrap_or_else(|| "clang".into()))
        .args(["-O2", "-S", "-emit-llvm"])
        .arg(dir.join("prog.ll"))
        .args(["-o", "-"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let optimized = String::from_utf8(output.stdout).unwrap();
    let mut checked = false;
    for unit in optimized.split("\ndefine ").skip(1) {
        let Some((header, body)) = unit.split_once('\n') else {
            continue;
        };
        if !header.contains("operation") || !body.split("\n}").next().unwrap().contains("recipe") {
            continue;
        }
        let body = body.split("\n}").next().unwrap();
        let entry = body
            .lines()
            .skip(1)
            .take_while(|line| !line.is_empty())
            .collect::<Vec<_>>();
        let mut tests = 0;
        for line in &entry {
            if line.contains(" = icmp ") {
                tests += 1;
            } else {
                assert!(
                    line.contains(" = alloca ") || line.trim().starts_with("br i1 "),
                    "unexpected work before the success branch: {line}"
                );
            }
        }
        assert_eq!(tests, 1, "expected just the input test: {entry:?}");
        let direct_return = entry.last().unwrap().split("label %").skip(1).any(|target| {
            let label = format!("{}:", target.split(',').next().unwrap());
            let mut arm = body.lines().skip_while(|line| !line.starts_with(&label)).skip(1);
            arm.find(|line| !line.contains(" = phi "))
                .is_some_and(|line| line.trim().starts_with("ret "))
        });
        assert!(direct_return, "success must return without running metadata code");
        checked = true;
    }
    assert!(checked, "missing optimized operation worker");
}

#[test]
fn metadata_rejects_effects_and_restricted_payloads() {
    check_sources(
        common::cinch_corpus::source("try_catch", "metadata_rejects_effects_and_restricted_payloads"),
        "meta-many",
    )
    .expect("ordinary payload");
    expect_err(
        "meta-linear",
        common::cinch_corpus::source("try_catch", "metadata_rejects_effects_and_restricted_payloads_2"),
        &["meta requires a %many value type"],
    );
    expect_err(
        "meta-linear-capture",
        common::cinch_corpus::source("try_catch", "metadata_rejects_effects_and_restricted_payloads_3"),
        &["meta cannot capture"],
    );
    expect_err(
        "meta-affine",
        common::cinch_corpus::source("try_catch", "metadata_rejects_effects_and_restricted_payloads_4"),
        &["meta requires a %many value type"],
    );
    expect_err(
        "meta-affine-capture",
        common::cinch_corpus::source("try_catch", "metadata_rejects_effects_and_restricted_payloads_5"),
        &["meta cannot capture"],
    );
    expect_err(
        "meta-restricted-pure-rest",
        common::cinch_corpus::source("try_catch", "metadata_rejects_effects_and_restricted_payloads_6"),
        &["meta requires a %many value type"],
    );
    expect_err(
        "meta-effectful",
        common::cinch_corpus::source("try_catch", "metadata_rejects_effects_and_restricted_payloads_7"),
        &["must be pure", "effect row", "effects"],
    );
}

#[test]
fn typed_metadata_filters_by_constructor_and_preserves_unwind_order() {
    let source = common::cinch_corpus::source(
        "try_catch",
        "typed_metadata_filters_by_constructor_and_preserves_unwind_order",
    );
    assert_eq!(run_program("typed-metadata", source), 37);
}

#[test]
fn catch_must_belong_to_an_equation() {
    expect_err(
        "top-level-catch",
        common::cinch_corpus::source("try_catch", "catch_must_belong_to_an_equation"),
        &["indent `catch`"],
    );
    expect_err(
        "retired-catch",
        common::cinch_corpus::source("try_catch", "catch_must_belong_to_an_equation_2"),
        &["try-result"],
    );
}

#[test]
fn deep_effectful_tail_loop_keeps_a_bounded_trace() {
    let source = common::cinch_corpus::source("try_catch", "deep_effectful_tail_loop_keeps_a_bounded_trace");
    assert_eq!(run_program("trace-tail-loop", source), 7);
}

#[test]
fn explicit_witnesses_survive_throw_and_metadata() {
    let source = common::cinch_corpus::source("try_catch", "explicit_witnesses_survive_throw_and_metadata");
    assert_eq!(run_program("trace-witnesses", source), 7);
}

#[test]
fn witness_requires_evidence_at_the_capture_site() {
    let source = common::cinch_corpus::source("try_catch", "witness_requires_evidence_at_the_capture_site");
    expect_err("trace-witness-missing", source, &["Retryable"]);
}

#[test]
fn redaction_also_hides_witness_dictionaries() {
    let source = common::cinch_corpus::source("try_catch", "redaction_also_hides_witness_dictionaries");
    assert_eq!(run_program("trace-witness-redact", source), 7);
}

#[test]
fn imported_witness_visitors_use_the_producer_evidence() {
    let producer =
        common::cinch_corpus::source("try_catch", "imported_witness_visitors_use_the_producer_evidence");
    let client = common::cinch_corpus::source(
        "try_catch",
        "imported_witness_visitors_use_the_producer_evidence_2",
    );
    let dir = common::project(
        "imported-witness",
        &[("producer.cinch", producer), ("Main.cinch", client)],
    );
    let exe = common::build(&dir, "Main.cinch", "prog").expect("build witness client");
    let result = Command::new(exe)
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_RC_DEBUG", "1")
        .output()
        .unwrap();
    assert_eq!(
        result.status.code(),
        Some(7),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(String::from_utf8_lossy(&result.stderr).contains("leaked=0"));
    common::cleanup(&dir);
}

#[test]
fn nested_tail_loops_keep_independent_trip_counts() {
    let source = common::cinch_corpus::source("try_catch", "nested_tail_loops_keep_independent_trip_counts");
    assert_eq!(run_program("nested-tail-traces", source), 7);
}

#[test]
fn qualified_witnesses_use_the_imported_signature() {
    let source = common::cinch_corpus::source("try_catch", "qualified_witnesses_use_the_imported_signature");
    assert_eq!(run_program("qualified-witness", source), 7);
}
