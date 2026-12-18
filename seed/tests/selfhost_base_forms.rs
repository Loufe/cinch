//! Forms the base library's engine, store and net modules are written in,
//! which the self-hosted compiler has to read when it compiles those
//! modules from source: a foreign import of no parameters, a `Fin n`
//! action parameter read by its pattern, and a container whose region
//! parameter no constructor mentions.
//!
//! Every program runs through the selected frontend.

mod common;

use common::source_frontend::{check_sources, run_source};

fn case(name: &str) -> &'static str {
    common::cinch_corpus::source("selfhost_base_forms", name)
}

/// `name: [E] T` imports a C function of no arguments, run each time
/// `name` is.
#[test]
fn a_foreign_import_of_no_parameters_runs() {
    let code = run_source(case("a_foreign_import_of_no_parameters_runs"))
        .unwrap_or_else(|error| panic!("a foreign import of no parameters does not build: {error}"));
    assert_eq!(code, 0, "the import returned a different process each call, or none");
}

/// The model checker enumerates a `Fin 2` action parameter, and the
/// action reads the index with `Fin i _`: both indices are tried, so the
/// invariant that only holds while the second lamp stays dark is refused.
#[test]
fn a_fin_action_parameter_is_read_by_its_pattern() {
    check_sources(case("a_fin_action_parameter_is_read_by_its_pattern"), "<test>")
        .unwrap_or_else(|error| panic!("the machine does not step over its `Fin 2` parameter: {error}"));
    let error = check_sources(case("a_fin_action_parameter_reaches_every_index"), "<test>")
        .expect_err("the second index is never tried");
    assert!(error.contains("temporal safety violation"), "the refusal names the violation: {error}");
}

/// `Deque r a` and `HashTable r k v` mention `r` in no constructor; an
/// importer still applies them to a region.
#[test]
fn a_region_container_keeps_its_region_through_an_interface() {
    check_sources(case("a_region_container_keeps_its_region_through_an_interface"), "<test>")
        .unwrap_or_else(|error| panic!("the container's region parameter lost its kind: {error}"));
}

/// A step tests `nat-rem s.mask 2 == 1`: the checker divides, and reads
/// the class method `==` where the step names it. The mask alternates
/// between 0 and 1, so the bound holds and the claim that it stays 0 is
/// refused.
#[test]
fn a_machine_step_compares_a_remainder() {
    check_sources(case("a_machine_step_compares_a_remainder"), "<test>")
        .unwrap_or_else(|error| panic!("the machine does not step through the comparison: {error}"));
    let error = check_sources(case("a_machine_step_compares_a_remainder_2"), "<test>")
        .expect_err("the odd mask is never reached");
    assert!(error.contains("temporal safety violation"), "the refusal names the violation: {error}");
}

/// `sub-sat-u64 rem 1` under the guard `rem /= 0` is `rem - 1`: the
/// loop needs no `#[diverges]` on either compiler.
#[test]
fn a_loop_steps_by_a_truncating_subtraction() {
    check_sources(case("a_loop_steps_by_a_truncating_subtraction"), "<test>")
        .unwrap_or_else(|error| panic!("the countdown is not proved to terminate: {error}"));
}

/// A record field `pop: [IO] Pair` holds a nullary effectful value whose
/// result is a 16-byte unboxed record. Running it hands the closure the
/// out pointer it writes that record through.
#[test]
fn a_nullary_effect_returns_an_unboxed_record() {
    let code = run_source(case("a_nullary_effect_returns_an_unboxed_record"))
        .unwrap_or_else(|error| panic!("the nullary effect does not build: {error}"));
    assert_eq!(code, 0, "the record's second field did not come back as written");
}

/// `#[stable(M)]` is model-checked as `<>[] P`: a latch that stays set is
/// accepted, one that ends dropped is refused, and one that drops once
/// before holding for good is accepted.
#[test]
fn a_stable_machine_property_is_checked() {
    check_sources(case("a_stable_machine_property_is_checked"), "<test>")
        .unwrap_or_else(|error| panic!("the latch is not accepted as stable: {error}"));
    let error = check_sources(case("a_stable_machine_property_is_checked_2"), "<test>")
        .expect_err("a latch that drops is not stable");
    assert!(error.contains("temporal stability violation"), "the refusal names the violation: {error}");
    check_sources(case("a_stable_machine_property_is_checked_3"), "<test>")
        .unwrap_or_else(|error| panic!("a flag that drops once and then holds is stable: {error}"));
}

/// `if d /= 0 then div-u64 a d` and its `==`, `>` and `U128` forms: the
/// branch condition on a machine word is the divisor's evidence.
#[test]
fn a_branch_on_a_machine_word_gives_its_fact() {
    check_sources(case("a_branch_on_a_machine_word_gives_its_fact"), "<test>")
        .unwrap_or_else(|error| panic!("the branch does not establish the divisor: {error}"));
}

/// `#[recurrence(M, fair = [...])]` on a machine states that the predicate
/// holds again and again on every fair run: a counter that wraps to zero is
/// accepted, one that sticks at its top is refused, and so is a `to` clause.
#[test]
fn a_machine_recurrence_property_is_checked() {
    check_sources(case("a_machine_recurrence_property_is_checked"), "<test>")
        .unwrap_or_else(|error| panic!("the wrapping counter does not recur at zero: {error}"));
    let error = check_sources(case("a_machine_recurrence_property_is_checked_2"), "<test>")
        .expect_err("a counter that sticks never returns to zero");
    assert!(error.contains("fair cycle"), "the refusal shows the cycle: {error}");
    let error = check_sources(case("a_machine_recurrence_property_is_checked_3"), "<test>")
        .expect_err("recurrence takes no `to` clause");
    assert!(error.contains("takes no `to` clause"), "the refusal names the clause: {error}");
}

/// `bv_decide` reads a prim whose body broadcasts one byte across the
/// sixteen lanes of a `U128` (`insertelement`, then a zero-mask
/// `shufflevector`), the form the bit-sliced AES proofs depend on.
#[test]
fn a_bit_vector_proof_reads_a_lane_splat() {
    check_sources(case("a_bit_vector_proof_reads_a_lane_splat"), "<test>")
        .unwrap_or_else(|error| panic!("the lane splat is not read: {error}"));
}

/// A let-bound word in a `bv_decide` goal is named once however often the
/// body uses it, so a circuit whose written-out form is exponential in its
/// depth is still proved, and a false claim about it is still refuted.
#[test]
fn a_bit_vector_proof_shares_a_let_bound_word() {
    check_sources(case("a_bit_vector_proof_shares_a_let_bound_word"), "<test>")
        .unwrap_or_else(|error| panic!("the shared circuit is not proved: {error}"));
    let error = check_sources(case("a_bit_vector_proof_shares_a_let_bound_word_2"), "<test>")
        .expect_err("the circuit is not the identity");
    assert!(error.contains("Disproved"), "the refusal carries a counterexample: {error}");
}

/// A `#[decreases]` measure is checked under the requirements its function
/// states on its own parameters, and is refused without them.
#[test]
fn a_measure_reads_the_requirements_of_its_function() {
    check_sources(case("a_measure_reads_the_requirements_of_its_function"), "<test>")
        .unwrap_or_else(|error| panic!("the requirement does not bound the measure: {error}"));
    let error = check_sources(case("a_measure_reads_the_requirements_of_its_function_2"), "<test>")
        .expect_err("the measure has no lower bound");
    assert!(error.contains("decreases"), "the refusal names the measure: {error}");
}
