//! Slice 0b: strict `let` / `where` / `letrec` purity and explicit `do`
//! mutation sequencing.
//!
//! Verified against both the Rust seed and the Stage 3 self-hosted compiler via
//! `common::source_frontend`.

mod common;

use common::source_frontend::{check_sources, run_source};

fn expect_checks(name: &str, src: &str) {
    match check_sources(src, "<test>") {
        Ok(_) => {}
        Err(e) => panic!("{name}: expected program to check, got error: {e}"),
    }
}

fn expect_err(name: &str, src: &str, needles: &[&str]) {
    match check_sources(src, "<test>") {
        Ok(_) => panic!("{name}: expected compile error containing {needles:?}, but checked"),
        Err(e) => {
            let msg = e.to_string();
            for n in needles {
                assert!(
                    msg.contains(n),
                    "{name}: error {msg:?} does not contain {n:?}"
                );
            }
        }
    }
}

fn expect_run(name: &str, src: &str, expected: i32) {
    match run_source(src) {
        Ok(code) => assert_eq!(code, expected, "{name}: expected exit {expected}, got {code}"),
        Err(e) => panic!("{name}: compilation failed: {e}"),
    }
}

#[test]
fn user_effect_in_let_is_rejected() {
    expect_err(
        "user-effect-in-let",
        common::cinch_corpus::source("pure_let_sequencing", "user_effect_in_let_is_rejected"),
        &["a `let` or `where` binding must be pure"],
    );
}

#[test]
fn io_effect_in_where_is_rejected() {
    expect_err(
        "io-effect-in-where",
        common::cinch_corpus::source("pure_let_sequencing", "io_effect_in_where_is_rejected"),
        &["a `let` or `where` binding must be pure"],
    );
}

#[test]
fn effect_in_do_let_statement_is_rejected() {
    expect_err(
        "effect-in-do-let",
        common::cinch_corpus::source("pure_let_sequencing", "effect_in_do_let_statement_is_rejected"),
        &["a `let` statement in `do` must be pure"],
    );
}

#[test]
fn effect_in_letrec_value_binding_is_rejected() {
    expect_err(
        "effect-in-letrec",
        common::cinch_corpus::source("pure_let_sequencing", "effect_in_letrec_value_binding_is_rejected"),
        &["a `letrec` value binding must be pure"],
    );
}

#[test]
fn refset_in_let_is_rejected() {
    expect_err(
        "refset-in-let",
        common::cinch_corpus::source("pure_let_sequencing", "refset_in_let_is_rejected"),
        &["cannot mutate a `Mut` borrow"],
    );
}

#[test]
fn refset_in_where_is_rejected() {
    expect_err(
        "refset-in-where",
        common::cinch_corpus::source("pure_let_sequencing", "refset_in_where_is_rejected"),
        &["cannot mutate a `Mut` borrow"],
    );
}

#[test]
fn refset_in_do_let_is_rejected() {
    expect_err(
        "refset-in-do-let",
        common::cinch_corpus::source("pure_let_sequencing", "refset_in_do_let_is_rejected"),
        &["cannot mutate a `Mut` borrow"],
    );
}

#[test]
fn indirect_mut_helper_in_let_is_rejected() {
    expect_err(
        "indirect-mut-helper-in-let",
        common::cinch_corpus::source("pure_let_sequencing", "indirect_mut_helper_in_let_is_rejected"),
        &["cannot mutate a `Mut` borrow"],
    );
}

#[test]
fn closed_with_local_in_let_is_pure_and_runs() {
    expect_run(
        "closed-with-local-in-let",
        common::cinch_corpus::source("pure_let_sequencing", "closed_with_local_in_let_is_pure_and_runs"),
        42,
    );
}

#[test]
fn lazy_memo_tilde_let_remains_allowed() {
    expect_run(
        "lazy-memo-tilde-let",
        common::cinch_corpus::source("pure_let_sequencing", "lazy_memo_tilde_let_remains_allowed"),
        42,
    );
}

#[test]
fn do_sequencing_propagates_refset_post_write_facts_and_runs() {
    expect_checks(
        "do-refset-post-write-fact",
        common::cinch_corpus::source("pure_let_sequencing", "do_sequencing_propagates_refset_post_write_facts_and_runs"),
    );

    expect_run(
        "do-sequencing-order",
        common::cinch_corpus::source("pure_let_sequencing", "do_sequencing_propagates_refset_post_write_facts_and_runs_2"),
        18,
    );
}

#[test]
fn do_tuple_bind_destructures_irrefutable_tuples() {
    expect_run(
        "do-tuple-bind",
        common::cinch_corpus::source("pure_let_sequencing", "do_tuple_bind_destructures_irrefutable_tuples"),
        42,
    );
}
