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

#[test]
fn neither_premise_alone_determines_the_unique_dictionary() {
    for case in ["intersection", "joint_call"] {
        assert_eq!(run_source(source("tabled_dict", case)).unwrap_or_else(|e| panic!("{case}: {e}")), 42);
    }
}

#[test]
fn an_unproductive_alternative_cannot_hide_a_base_answer() {
    assert_eq!(run_source(source("tabled_dict", "recursive_answers")).unwrap(), 42);
}

#[test]
fn missing_and_nonunique_intersections_never_pick_a_factory() {
    for case in ["two_answers", "no_intersection"] {
        let msg = check_sources(source("tabled_dict", case), "Main.cinch").unwrap_err();
        assert!(msg.contains("ambiguous"), "{case}: {msg}");
    }
}

#[test]
fn a_recursive_consumer_accepts_a_later_base_answer() {
    assert_eq!(run_source(source("tabled_dict", "productive")).unwrap(), 42);
}

#[test]
fn shared_generator_consumers_keep_their_own_type_arguments() {
    assert_eq!(run_source(source("tabled_dict", "independent_consumers")).unwrap(), 42);
}

#[test]
fn shared_type_in_tuple_and_pure_arrow_patterns() {
    for case in ["tuple_join", "function_join"] {
        assert_eq!(run_source(source("tabled_dict", case)).unwrap_or_else(|e| panic!("{case}: {e}")), 42);
    }
}

#[test]
fn covering_goal_avoids_the_six_way_cartesian_product() {
    assert_eq!(run_source(source("tabled_dict", "covering_join")).unwrap(), 42);
}

#[test]
fn long_recursive_search_and_evidence_replay_reach_the_last_answer() {
    use common::cinch_corpus::fill;
    let n = 72;
    let links: String = (1..=n).map(|i| fill(source("tabled_dict", "link"),
        &[("i", &i.to_string()), ("prev", &(i - 1).to_string())])).collect();
    let program = fill(source("tabled_dict", "long_chain"), &[("links", &links), ("n", &n.to_string())]);
    assert_eq!(run_source(&program).unwrap(), 42);
}

#[test]
fn parallel_join_checks_all_rows_before_committing() {
    use common::cinch_corpus::fill;
    let row = source("tabled_dict", "domain_row");
    for overlap in [1, 0, 2] {
        let facts: String = (0..1024).map(|i| {
            let side = if i < overlap { "L" } else { "R" };
            fill(row, &[("i", &i.to_string()), ("side", side)])
        }).collect();
        let program = fill(source("tabled_dict", "large_domains"), &[("facts", &facts)]);
        let result = check_sources(&program, "Main.cinch");
        if overlap == 1 {
            result.unwrap();
        } else {
            let msg = result.unwrap_err();
            assert!(msg.contains("ambiguous"), "{overlap} shared rows: {msg}");
        }
    }
}
