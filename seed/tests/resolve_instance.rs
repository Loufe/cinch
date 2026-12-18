//! Slice 5: coherent prioritized `resolve instance` ladders and extending DAGs.

mod common;

use std::process::Command;

fn run_program(tag: &str, source: &str) -> i32 {
    let dir = common::project(tag, &[("Main.cinch", source)]);
    run_project(&dir)
}

fn run_project(dir: &std::path::Path) -> i32 {
    let exe = common::build(&dir, "Main.cinch", "prog").expect("build resolve-instance program");
    let out = Command::new(&exe)
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_RC_DEBUG", "1")
        .output()
        .expect("run resolve-instance program");
    out.status.code().expect("exit code")
}

#[test]
fn resolve_rejects_negative_cycles_even_without_a_use_site() {
    for (tag, source) in [
        (
            "self",
            common::cinch_corpus::source(
                "resolve_instance",
                "resolve_rejects_negative_cycles_even_without_a_use_site",
            ),
        ),
        (
            "indirect",
            common::cinch_corpus::source(
                "resolve_instance",
                "resolve_rejects_negative_cycles_even_without_a_use_site_2",
            ),
        ),
        (
            "ordinary",
            common::cinch_corpus::source(
                "resolve_instance",
                "resolve_rejects_negative_cycles_even_without_a_use_site_3",
            ),
        ),
    ] {
        let dir = common::project(tag, &[("Main.cinch", source)]);
        let err = common::build(&dir, "Main.cinch", "prog").expect_err("negative dependency cycle");
        assert!(err.contains("unstratified resolve instance"), "{tag}: {err}");
    }
}

#[test]
fn resolution_lint_observes_only_the_winning_clause() {
    let source = common::cinch_corpus::source(
        "resolve_instance",
        "resolution_lint_observes_only_the_winning_clause",
    );
    let dir = common::project("resolve-audit", &[("Main.cinch", source)]);
    let err = common::build(&dir, "Main.cinch", "prog").expect_err("lint must see the ranked winner");
    assert!(err.contains("prohibited codec selected"), "{err}");
    let allowed = common::cinch_corpus::source(
        "resolve_instance",
        "resolution_lint_observes_only_the_winning_clause_2",
    );
    assert_eq!(run_program("resolve-audit-loser", allowed), 4);
}

#[test]
fn resolve_payload_codecs_across_modules() {
    let policy = common::cinch_corpus::source("resolve_instance", "resolve_payload_codecs_across_modules");
    let app = common::cinch_corpus::source("resolve_instance", "resolve_payload_codecs_across_modules_2");
    let dir = common::project("resolve-codecs", &[("codecs.cinch", policy), ("Main.cinch", app)]);
    assert_eq!(run_project(&dir), 129);
}

#[test]
fn resolve_ladder_selects_clause_by_equality_guard() {
    let source = common::cinch_corpus::source(
        "resolve_instance",
        "resolve_ladder_selects_clause_by_equality_guard",
    );
    assert_eq!(run_program("resolve-guards", source), 12);
}

#[test]
fn explicit_instance_overrides_resolve_ladder() {
    let source =
        common::cinch_corpus::source("resolve_instance", "explicit_instance_overrides_resolve_ladder");
    assert_eq!(run_program("resolve-override", source), 9);
}

#[test]
fn resolve_ladder_falls_back_and_honors_relative_order() {
    let source = common::cinch_corpus::source(
        "resolve_instance",
        "resolve_ladder_falls_back_and_honors_relative_order",
    );
    assert_eq!(run_program("resolve-order", source), 79);
}

#[test]
fn resolve_extending_inherits_and_reorders_parent_clauses() {
    let source = common::cinch_corpus::source(
        "resolve_instance",
        "resolve_extending_inherits_and_reorders_parent_clauses",
    );
    assert_eq!(run_program("resolve-extending", source), 151);
}

#[test]
fn resolve_uses_first_ready_clause_not_smallest_depth() {
    let source = common::cinch_corpus::source(
        "resolve_instance",
        "resolve_uses_first_ready_clause_not_smallest_depth",
    );
    assert_eq!(run_program("resolve-first-ready", source), 1);
}

#[test]
fn resolve_compares_all_rank_digits() {
    let source = common::cinch_corpus::source("resolve_instance", "resolve_compares_all_rank_digits");
    assert_eq!(run_program("resolve-multi-digit", source), 2);
}

#[test]
fn resolve_rejects_invalid_inheritance_and_order_references() {
    for (tag, source, expected) in [
        (
            "missing-parent",
            common::cinch_corpus::source(
                "resolve_instance",
                "resolve_rejects_invalid_inheritance_and_order_references",
            ),
            "unknown resolve instance parent",
        ),
        (
            "missing-label",
            common::cinch_corpus::source(
                "resolve_instance",
                "resolve_rejects_invalid_inheritance_and_order_references_2",
            ),
            "unknown resolve clause `y`",
        ),
        (
            "duplicate-label",
            common::cinch_corpus::source(
                "resolve_instance",
                "resolve_rejects_invalid_inheritance_and_order_references_3",
            ),
            "duplicate resolve clause `x`",
        ),
    ] {
        let dir = common::project(tag, &[("Main.cinch", source)]);
        let err = common::build(&dir, "Main.cinch", "prog").expect_err("invalid resolve ladder");
        assert!(err.contains(expected), "{tag}: {err}");
    }
}

#[test]
fn resolve_does_not_commit_a_polymorphic_fallback() {
    for (tag, source) in [
        (
            "prefix-equality",
            common::cinch_corpus::source(
                "resolve_instance",
                "resolve_does_not_commit_a_polymorphic_fallback",
            ),
        ),
        (
            "prefix-direct",
            common::cinch_corpus::source(
                "resolve_instance",
                "resolve_does_not_commit_a_polymorphic_fallback_2",
            ),
        ),
    ] {
        let dir = common::project(tag, &[("Main.cinch", source)]);
        let err = common::build(&dir, "Main.cinch", "prog").expect_err("a caller may choose Int");
        assert!(err.contains("prefix is not apart"), "{tag}: {err}");
    }
}

#[test]
fn resolve_defers_to_the_callers_dictionary_and_accepts_disjoint_heads() {
    let source = common::cinch_corpus::source(
        "resolve_instance",
        "resolve_defers_to_the_callers_dictionary_and_accepts_disjoint_heads",
    );
    assert_eq!(run_program("resolve-apart", source), 94);
}

#[test]
fn resolve_implicit_guards_ignore_named_evidence_unless_wired() {
    let source = common::cinch_corpus::source(
        "resolve_instance",
        "resolve_implicit_guards_ignore_named_evidence_unless_wired",
    );
    assert_eq!(run_program("resolve-named-guard", source), 26);
    let selected = common::cinch_corpus::source(
        "resolve_instance",
        "resolve_implicit_guards_ignore_named_evidence_unless_wired_2",
    );
    assert_eq!(run_program("resolve-selected-ladder", selected), 73);
}

#[test]
fn resolve_ladder_cycle_is_rejected() {
    let source = common::cinch_corpus::source("resolve_instance", "resolve_ladder_cycle_is_rejected");
    let dir = common::project("resolve-cycle", &[("Main.cinch", source)]);
    let err = common::build(&dir, "Main.cinch", "prog").expect_err("cycle must be rejected");
    assert!(err.contains("cycle"), "{err}");
}

#[test]
fn resolve_payload_codecs_from_object_without_source() {
    let policy = common::cinch_corpus::source("resolve_instance", "resolve_payload_codecs_across_modules");
    let app = common::cinch_corpus::source("resolve_instance", "resolve_payload_codecs_across_modules_2");
    assert_eq!(common::run_package_client("codecs", policy, app), 129);
}

#[test]
fn extend_policy_from_package_without_source() {
    let policy = common::cinch_corpus::source("resolve_instance", "resolve_payload_codecs_across_modules");
    let app = common::cinch_corpus::source("resolve_instance", "extend_policy_from_package_without_source");
    assert_eq!(common::run_package_client("codecs", policy, app), 40);
}
