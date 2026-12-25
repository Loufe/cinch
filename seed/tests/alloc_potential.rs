//! CT-196. A potential assertion bounds aggregate checked Core allocations
//! by the base plus the rate times the structural size of argument zero.

mod common;

use common::cinch_corpus::{fill, source};
use common::source_frontend::{check_source_interfaces, check_sources, run_source};

fn stage_compiler() -> bool {
    common::external_frontend::configured().unwrap().is_some()
}

fn claim(bound: &str) -> String {
    fill(source("alloc_potential", "claim"), &[("bound", bound)])
}

fn program(case: &str, contract: &str) -> String {
    fill(source("alloc_potential", case), &[("contract", contract)])
}

fn reject(case: &str, contract: &str, reason: &str) {
    let src = program(case, contract);
    let error = check_sources(&src, "Main.cinch")
        .expect_err(&format!("{case} unexpectedly accepted {contract}"));
    assert!(
        error.contains("potential") && error.contains(reason),
        "{case}: expected {reason:?} for {contract}, got {error}"
    );
}

#[test]
fn tight_bounds_preserve_results_on_shared_and_disjoint_paths() {
    for (case, bound) in [
        ("zero", "0,0"),
        ("branch", "1,0"),
        ("chain", "1,0"),
        ("hidden", "2,0"),
        ("fork", "2,1"),
    ] {
        let control = run_source(&program(case, "")).unwrap();
        assert_eq!(control, 0, "{case} control");
        if stage_compiler() {
            let checked = run_source(&program(case, &claim(bound))).unwrap();
            assert_eq!(checked, control, "{case} with potential({bound})");
        }
    }
}

#[test]
fn each_recursive_call_pays_base_and_every_constructor_is_charged() {
    if !stage_compiler() {
        return;
    }
    reject("fork", &claim("2,0"), "base");
    reject("fork", &claim("1,1"), "requires rate");
    reject("hidden", &claim("1,0"), "requires rate");
}

#[test]
fn structural_credit_cannot_be_duplicated_or_moved_between_arguments() {
    if !stage_compiler() {
        return;
    }
    for (case, reason) in [
        ("alias", "already spent"),
        ("nested", "already spent"),
        ("wrong_argument", "strict child"),
        ("opaque", "unverified"),
        ("guard", "guard"),
    ] {
        check_sources(&program(case, ""), "Main.cinch").unwrap();
        reject(case, &claim("8,1"), reason);
    }
}

#[test]
fn matching_a_node_twice_cannot_replenish_its_credit() {
    if !stage_compiler() {
        return;
    }
    for case in ["inside", "reread", "spare"] {
        check_sources(&program(case, &claim("2,0")), "Main.cinch").unwrap();
        reject(case, &claim("1,0"), "requires rate 2");
    }
    reject("revisit", &claim("8,1"), "already spent");
}

#[test]
fn require_one_pair_of_nonnegative_decimal_literals() {
    if !stage_compiler() {
        return;
    }
    for invalid in ["", "1", ",0", "1,", "-1,0", "1,-1", "1, 0", "1,0,2", "n,0"] {
        reject("zero", &claim(invalid), "potential");
    }
    // Both bounds would hold separately. Neither may silently shadow the other.
    let repeated = program("zero", &(claim("0,0") + &claim("2,1")));
    let error = check_sources(&repeated, "Main.cinch").unwrap_err();
    assert!(error.contains("two `alloc` attributes"), "{error}");
}

#[test]
fn interface_records_a_canonical_rate_and_base() {
    if !stage_compiler() {
        return;
    }
    let src = program("branch", &claim("001,00"));
    let interfaces = check_source_interfaces(&src, "Main.cinch").unwrap();
    let main = interfaces.iter().find(|i| i.module == "Main").unwrap();
    let assertion = main.assertions.iter().find(|a| a.name == "copy").unwrap();
    assert!(
        assertion.facts.iter().any(|f| f == "alloc=potential(1,0)"),
        "{:?}",
        assertion.facts
    );
}
