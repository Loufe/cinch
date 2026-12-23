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

#[test]
fn dag_shared_fallback_avoids_duplicate_tag_loads_and_one_case_switches() {
    let src = common::cinch_corpus::source("decision_tree_patterns", "dag_shared_fallback_ir");
    assert_eq!(run_main("dtree_dag_shared", src), 0);

    // Stage 3 `decision-tree.cinch` hash-conses internal fallback nodes and
    // lowers 1-arm switches to `icmp eq`.
    if std::env::var_os("CINCH_TEST_COMPILER").is_some() {
        let llvm = common::source_frontend::emit_ir(src).unwrap();
        let eval_defs: Vec<&str> = llvm
            .split("\ndefine ")
            .filter(|d| {
                d.lines().next().is_some_and(|l| {
                    (l.contains("eval-add") || l.contains("eval$2dadd")) && !l.contains(".app")
                })
            })
            .collect();
        assert!(!eval_defs.is_empty(), "eval-add was not emitted");
        for eval_fn in &eval_defs {
            let body = eval_fn.split("\n}").next().unwrap();
            let tag_shifts = body.matches("lshr i64 ").count();
            assert!(
                tag_shifts <= 3,
                "expected DAG-shared eval-add to extract at most 3 header tags (root, left, right), got {tag_shifts}:\n{body}"
            );
            let one_arm_switches = body
                .split("switch i64 ")
                .skip(1)
                .filter(|s| {
                    s.split(']').next()
                        .is_some_and(|tbl| tbl.matches("label %").count() <= 2)
                })
                .count();
            assert_eq!(
                one_arm_switches, 0,
                "expected no 1-entry switch i64 in eval-add:\n{body}"
            );
        }
    }
}

#[test]
fn niche_option_bool_dispatch_runs_and_avoids_double_sentinel_checks() {
    let src = common::cinch_corpus::source("decision_tree_patterns", "niche_option_single_test");
    assert_eq!(run_main("dtree_niche_opt", src), 0);

    if std::env::var_os("CINCH_TEST_COMPILER").is_some() {
        let llvm = common::source_frontend::emit_ir(src).unwrap();
        let defs: Vec<&str> = llvm
            .split("\ndefine ")
            .filter(|d| {
                d.lines().next().is_some_and(|l| {
                    (l.contains("opt-pair") || l.contains("opt$2dpair")) && !l.contains(".app")
                })
            })
            .collect();
        assert!(!defs.is_empty(), "opt-pair was not emitted");
        for def in &defs {
            let body = def.split("\n}").next().unwrap();
            assert!(
                !body.contains("dtfail") && !body.contains("switch i64 "),
                "exhaustive Option Bool decision tree should use direct 2-way branches without dtfail/switch:\n{body}"
            );
        }
    }
}

#[test]
fn nontail_multi_clause_function_uses_decision_tree() {
    let src = common::cinch_corpus::source("decision_tree_patterns", "nontail_multi_clause_dtree");
    assert_eq!(run_main("dtree_nontail_clause", src), 0);

    let llvm = common::source_frontend::emit_ir(src).unwrap();
    let defs: Vec<&str> = llvm
        .split("\ndefine ")
        .filter(|d| {
            d.lines().next().is_some_and(|l| {
                (l.contains("combine-clauses") || l.contains("combine$2dclauses"))
                    && !l.contains(".app")
            })
        })
        .collect();
    assert!(!defs.is_empty(), "combine-clauses was not emitted");
    for def in &defs {
        let body = def.split("\n}").next().unwrap();
        let tag_shifts = body.matches("lshr i64 ").count();
        assert!(
            tag_shifts <= 4,
            "expected combine-clauses to extract at most 4 header tags, got {tag_shifts}:\n{body}"
        );
    }
}

#[test]
fn dtree_nested_reuse_emits_unique_check_and_runs_leak_free() {
    let src = common::cinch_corpus::source("decision_tree_patterns", "dtree_nested_reuse_no_leak");
    assert_eq!(run_main("dtree_nested_reuse", src), 0);

    if std::env::var_os("CINCH_TEST_COMPILER").is_some() {
        let llvm = common::source_frontend::emit_ir(src).unwrap();
        let defs: Vec<&str> = llvm
            .split("\ndefine ")
            .filter(|d| {
                d.lines().next().is_some_and(|l| {
                    (l.contains("rewrite-nested") || l.contains("rewrite$2dnested"))
                        && !l.contains(".app")
                })
            })
            .collect();
        assert!(!defs.is_empty(), "rewrite-nested was not emitted");
        let any_unique = defs.iter().any(|d| {
            let body = d.split("\n}").next().unwrap();
            body.contains("@cinch.typed.rc.unique")
        });
        assert!(
            any_unique,
            "expected Stage 3 rewrite-nested decision tree to emit @cinch.typed.rc.unique"
        );
    }
}

#[test]
fn known_imm_arith_elides_boxed_add_and_mul_slow_paths() {
    let src = common::cinch_corpus::source("decision_tree_patterns", "known_imm_arith_elision");
    assert_eq!(run_main("known_imm_arith", src), 0);

    if std::env::var_os("CINCH_TEST_COMPILER").is_some() {
        let llvm = common::source_frontend::emit_ir(src).unwrap();
        let defs: Vec<&str> = llvm
            .split("\ndefine ")
            .filter(|d| {
                d.lines().next().is_some_and(|l| {
                    (l.contains("compute-bounded") || l.contains("compute$2dbounded"))
                        && !l.contains(".app")
                })
            })
            .collect();
        assert!(!defs.is_empty(), "compute-bounded was not emitted");
        for def in &defs {
            let body = def.split("\n}").next().unwrap();
            assert!(
                !body.contains("@cinch_int_add") && !body.contains("@cinch_int_mul"),
                "expected bounded-immediate arithmetic to elide @cinch_int_add and @cinch_int_mul:\n{body}"
            );
        }
    }
}
