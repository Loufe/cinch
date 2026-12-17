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
