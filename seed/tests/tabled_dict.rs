//! Exercise the same source through the seed and the self-hosted frontend.
mod common;

use common::cinch_corpus::source;
use common::source_frontend::{check_sources, run_source};

#[test]
fn repeated_methods_select_evidence_for_each_concrete_type() {
    assert_eq!(run_source(source("tabled_dict", "batched_methods")).unwrap(), 42);
}

#[test]
fn shared_answers_respect_lexical_shadowing() {
    let program = source("tabled_dict", "with_shadowing_preserves_scope_soundness");
    assert_eq!(run_source(program).unwrap(), 42);
}

#[test]
fn cyclic_instances_report_the_chain() {
    for case in [
        "direct_instance_cycle_is_rejected_immediately",
        "mutual_branching_instance_cycle_is_rejected_immediately",
    ] {
        let msg = check_sources(source("tabled_dict", case), "Main.cinch").unwrap_err();
        assert!(msg.contains("recursive instance cycle") && msg.contains("->"), "{msg}");
    }
}

#[test]
fn polymorphic_family_reduces_shared_subexpressions() {
    assert_eq!(run_source(source("tabled_dict", "family_diamond")).unwrap(), 42);
}

#[test]
fn concrete_calls_use_the_instance_body() {
    assert_eq!(run_source(source("tabled_dict", "instance_bodies")).unwrap(), 42);
}

#[test]
fn carrier_paths_reject_implicit_back_edges() {
    let msg = check_sources(source("tabled_dict", "carrier_cycle"), "Main.cinch").unwrap_err();
    assert!(msg.contains("cyclic `Represent` chain"), "{msg}");
}

#[test]
fn carrier_paths_keep_both_conversion_steps() {
    assert_eq!(run_source(source("tabled_dict", "carrier_chain")).unwrap(), 42);
}

#[test]
fn later_premise_fixes_the_ambiguous_witness() {
    assert_eq!(run_source(source("tabled_dict", "resume_open")).unwrap(), 42);
}
