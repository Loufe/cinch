//! End-to-end and IR tests for Maranget/Jacobs decision-tree pattern match
//! compilation in the Stage 3 self-hosted compiler.

mod common;
use cinch::driver::Mode;

fn run_main(tag: &str, src: &str) -> i32 {
    let dir = common::project(tag, &[("Main.cinch", src)]);
    let code = common::drive(Mode::Run, &dir, "Main.cinch", None)
        .unwrap_or_else(|e| panic!("{tag}: compilation/run failed: {e}"));
    common::cleanup(&dir);
    code
}

#[test]
fn nested_adt_eval_runs_with_expected_checksum() {
    let src = common::cinch_corpus::source("decision_tree_patterns", "nested_adt_eval");
    assert_eq!(run_main("dtree_nested_adt", src), 42);
}

#[test]
fn tuple_matrix_and_as_patterns_run_cleanly() {
    let src = common::cinch_corpus::source("decision_tree_patterns", "tuple_matrix_and_as_patterns");
    assert_eq!(run_main("dtree_tuple_as", src), 0);
}

#[test]
fn guarded_matrix_owned_fallthrough_preserves_ownership() {
    let src = common::cinch_corpus::source("decision_tree_patterns", "guarded_matrix_owned_fallthrough");
    assert_eq!(run_main("dtree_guarded_owned", src), 0);
}

#[test]
fn multi_clause_niche_and_bool_clauses_run_cleanly() {
    let src = common::cinch_corpus::source("decision_tree_patterns", "multi_clause_niche_and_bool");
    assert_eq!(run_main("dtree_multi_clause", src), 0);
}

#[test]
fn single_ctor_unpack_and_tuple_dispatch_emit_minimal_header_loads() {
    let src = common::cinch_corpus::source("decision_tree_patterns", "stage3_ir_single_header_load");
    let llvm = common::source_frontend::emit_ir(src).unwrap();

    let pair_defs: Vec<&str> = llvm
        .split("\ndefine ")
        .filter(|d| {
            d.lines().next().is_some_and(|l| {
                (l.contains("pair-sum") || l.contains("pair$2dsum")) && !l.contains(".app")
            })
        })
        .collect();
    assert!(!pair_defs.is_empty(), "pair-sum was not emitted");
    for pair_fn in &pair_defs {
        let pair_body = pair_fn.split("\n}").next().unwrap();
        let tag_shifts = pair_body.matches("lshr i64 ").count();
        assert!(
            tag_shifts <= 4,
            "expected decision tree to test pair-sum headers at most 4 times (not 12+ linear chains), got {tag_shifts}:\n{pair_body}"
        );
    }

    let unwrap_defs: Vec<&str> = llvm
        .split("\ndefine ")
        .filter(|d| {
            d.lines().next().is_some_and(|l| {
                (l.contains("unwrap-id") || l.contains("unwrap$2did")) && !l.contains(".app")
            })
        })
        .collect();
    assert!(!unwrap_defs.is_empty(), "unwrap-id was not emitted");
    for unwrap_fn in &unwrap_defs {
        let unwrap_body = unwrap_fn.split("\n}").next().unwrap();
        assert!(
            !unwrap_body.contains("switch i64 ") && !unwrap_body.contains("lshr i64 "),
            "single-ctor Wrap should unpack without tag branches:\n{unwrap_body}"
        );
    }
}
