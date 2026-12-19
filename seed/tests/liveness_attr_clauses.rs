//! The clauses of `#[liveness(M, ...)]`: `to` turns the claim into a
//! leads-to, `fair` and `assume` restrict the runs it ranges over, and a
//! clause the attribute does not know is refused.
//!
//! Every program runs through the selected frontend, so the self-hosted
//! compiler reads the clauses the same way the seed does.

mod common;

use common::source_frontend::check_sources;

fn case(name: &str) -> &'static str {
    common::cinch_corpus::source("liveness_attr_clauses", name)
}

fn refused(name: &str, needles: &[&str]) {
    let error = check_sources(case(name), "<test>").expect_err(name);
    for needle in needles {
        assert!(error.contains(needle), "{name}: expected `{needle}` in the refusal, got: {error}");
    }
}

/// `PA <-> PB` may loop in `PB` forever, so `PB ~> PA` fails until the
/// attribute declares `toA` fair.
#[test]
fn leads_to_needs_the_fair_clause() {
    refused("leads_to_fails_without_fairness", &["temporal liveness violation", "fromB"]);
    check_sources(case("leads_to_holds_with_a_fair_clause"), "<test>")
        .unwrap_or_else(|error| panic!("the fair clause is not read: {error}"));
}

/// An assumption every state satisfies leaves the claim as it was; one no
/// state satisfies proves nothing, and is refused.
#[test]
fn an_assumption_is_read_and_must_admit_a_state() {
    check_sources(case("an_assumption_restricts_the_claim"), "<test>")
        .unwrap_or_else(|error| panic!("the assume clause is not read: {error}"));
    refused("a_vacuous_assumption_is_refused", &["vacuous temporal contract", "0 reachable states"]);
}

/// A misspelled clause must not verify the weaker contract without it.
#[test]
fn a_misspelled_clause_is_refused() {
    refused("a_misspelled_clause_is_refused", &["strong_fair_each"]);
}
