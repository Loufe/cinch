//! Integration and `.rodata` IR verification suite for native Cinch-Syntax Datalog.
//!
//! Exercises `Table Open` / `Table Closed` phantom capabilities, `meta insert`,
//! `Query` comprehensions (`do`, `<-`, `<>`, `by`, `each`, `guard`, `any?`, `none?`,
//! `count`, `one`, `group-by`, `sort-by`), `query` fixed-point functions (top-level,
//! `where`-local, cyclic Magic-Set demand pruning, 2-relation mutual recursion,
//! stratified negation, `E-QUERY-STRATIFY`, `E-META-STRATIFY`, `E-META-TARGET`,
//! `E-META-CONFLICT`), monotone semilattice summaries (`query/min`, `query/max`),
//! 3-way cyclic triangles, Bancilhon multi-premise semi-naive deltas,
//! zero-keyword typed attributes (`meta/attr`, `meta/attr-defaults`), and immortal
//! `.rodata` `KIND_ARRAY` + `XIDT` CSR hash-index emission.
//!
//! All tests route through `common::source_frontend` so they run unchanged against
//! both the Rust seed and the Stage 3 self-hosted compiler.

mod common;

use common::cinch_corpus::source;
use common::source_frontend::{check_sources, emit_ir, run_source};

fn assert_runs_zero(case: &str) {
    let src = source("cinch_datalog", case);
    match run_source(&src) {
        Ok(code) => assert_eq!(code, 0, "case `{case}` exited with {code}"),
        Err(err) => panic!("case `{case}` failed to compile or run:\n{err}"),
    }
}

fn assert_refused_with(case: &str, needle: &str) {
    let src = source("cinch_datalog", case);
    match check_sources(&src, "Main.cinch") {
        Ok(()) => panic!("expected case `{case}` to be refused with `{needle}`, but it succeeded"),
        Err(err) => assert!(
            err.contains(needle),
            "expected case `{case}` diagnostic to contain `{needle}`, got:\n{err}"
        ),
    }
}

#[test]
fn open_and_closed_tables_with_distributed_meta_insert() {
    assert_runs_zero("open_closed_tables");
}

#[test]
fn closed_table_rejects_meta_insert_via_phantom_mode() {
    assert_refused_with("closed_insert_refused", "Closed");
}

#[test]
fn dynamic_meta_insert_target_is_refused() {
    assert_refused_with("dynamic_target_refused", "E-META-TARGET");
}

#[test]
fn open_keyed_table_allows_idempotent_duplicates_and_rejects_conflicts() {
    assert_runs_zero("open_keyed_idempotent");
    assert_refused_with("open_keyed_conflict", "E-META-CONFLICT");
}

#[test]
fn cyclic_reachability_magic_sets_local_query_and_compile_time_eval() {
    assert_runs_zero("cyclic_reachability_and_magic");
}

#[test]
fn mutual_recursion_and_stratified_negation() {
    assert_runs_zero("mutual_recursion_stratified");
    assert_refused_with("unstratified_negation_refused", "E-QUERY-STRATIFY");
    assert_refused_with("meta_unstratified_refused", "E-META-STRATIFY");
}

#[test]
fn monotone_semilattice_shortest_and_longest_paths() {
    assert_runs_zero("semilattice_shortest_path");
}

#[test]
fn triangles_and_bancilhon_multi_premise_seminaive() {
    assert_runs_zero("wcoj_triangles_and_seminaive");
}

#[test]
fn zero_keyword_typed_attributes_and_module_scoping() {
    assert_runs_zero("typed_attributes");
    assert_runs_zero("scoped_module_attributes");
    assert_refused_with("attr_wrong_target_refused", "audit");
    assert_refused_with("attr_bad_payload_refused", "Int");
}

#[test]
fn rodata_static_tables_and_xidt_csr_hash_index_emission() {
    assert_runs_zero("rodata_csr_lookup");

    let src = source("cinch_datalog", "rodata_csr_lookup");
    let ir = emit_ir(&src).expect("emit LLVM IR for rodata_csr_lookup");

    // 1. Precomputed `XIDT` (`\58\49\44\54` in LLVM hex-escaped byte array constants)
    //    open-addressed CSR hash-index slabs must live in `private unnamed_addr constant` `.rodata`.
    assert!(
        ir.contains("\\58\\49\\44\\54") || ir.contains("XIDT"),
        "expected `.rodata` `XIDT` (`\\\\58\\\\49\\\\44\\\\54`) CSR hash-index byte slab in LLVM IR:\n{}",
        &ir[..ir.len().min(3000)]
    );

    // 2. Converged table row arrays, index slabs, and `Table` wrappers must be emitted as
    //    immortal static `KIND_ARRAY` (`roarr`), `KIND_BYTES_STATIC` (`robytes`), and
    //    `KIND_CTOR` (`rotable` / `sctor`) `.rodata` constant globals!
    assert!(
        ir.contains("roarr")
            && ir.contains("robytes")
            && (ir.contains("rotable") || ir.contains("roctor") || ir.contains("sctor"))
            && ir.contains("private unnamed_addr constant"),
        "expected static `.rodata` `roarr`, `robytes`, and `rotable`/`roctor`/`sctor` constant globals in LLVM IR"
    );

    // 3. The user `mimes` table definition itself must not call `@cinch_array_from_list`
    //    at runtime (note: stdlib `data/array` itself defines a wrapper calling it when
    //    compiled from source on the seed).
    for chunk in ir.split("define ") {
        let header = chunk.lines().next().unwrap_or("");
        if header.contains("mimes") && !header.contains("__cinch_tbl_init_chk_") {
            assert!(
                !chunk.contains("@cinch_array_from_list"),
                "user table `mimes` must read directly from `.rodata`, not call `@cinch_array_from_list`:\n{chunk}"
            );
        }
    }
}

#[test]
fn meta_tables_must_reach_a_fixed_point() {
    assert_runs_zero("meta_finite_chain");
    assert_refused_with("meta_unbounded_chain", "E-META-CONVERGENCE");
}

#[test]
fn meta_and_runtime_count_the_same_distinct_rows() {
    assert_runs_zero("distinct_meta_count");
}

#[test]
fn ordinary_names_do_not_select_table_constructors() {
    assert_runs_zero("local_table_names");
}

#[test]
fn a_triangle_can_have_three_different_key_types() {
    assert_runs_zero("heterogeneous_triangle");
}

#[test]
fn recursive_arguments_preserve_value_boundaries() {
    assert_runs_zero("query_argument_identity");
}

#[test]
fn index_planning_preserves_ordinary_functions_and_local_binders() {
    assert_runs_zero("local_probe_names");
    assert_runs_zero("shadowed_table");
}

#[test]
fn imported_tables_and_query_calls_keep_their_defining_module() {
    assert_runs_zero("imported_relations");
    assert_runs_zero("renamed_relations");
}

#[test]
fn nested_record_fields_keep_their_declared_types() {
    assert_runs_zero("nominal_fields");
}

#[test]
fn aggregate_edges_follow_the_query_definition() {
    assert_runs_zero("ordinary_count");
    assert_refused_with("renamed_negative_cycle", "E-META-STRATIFY");
}

#[test]
fn lexical_bindings_hide_relations_only_in_their_scope() {
    assert_runs_zero("lexical_edges");
    assert_runs_zero("lexical_operator");
    assert_runs_zero("lexical_parameter");
    assert_refused_with("lexical_initializer", "E-META-STRATIFY");
}

#[test]
fn first_and_negated_existence_are_negative_dependencies() {
    assert_refused_with("one_negative_cycle", "E-META-STRATIFY");
    assert_refused_with("negative_existence", "E-META-STRATIFY");
}

#[test]
fn indexed_first_and_membership_agree_with_scans() {
    assert_runs_zero("first_and_membership");
    if std::env::var_os("CINCH_TEST_COMPILER").is_none() {
        return; // The seed checks semantics. Only Stage 3 selects these plans.
    }
    let ir = emit_ir(&source("cinch_datalog", "first_and_membership")).unwrap();
    let calls = |name: &str, callee: &str| {
        ir.split("define ").any(|body| {
            let header = body.lines().next().unwrap_or_default();
            header.contains(&format!(".Main.{name}#"))
                && body.lines().any(|line| line.contains("call ") && line.contains(callee))
        })
    };
    let fused = "query.one$2dby$2dindex";
    assert!(calls("direct", fused) && calls("projected", fused));
    assert!(calls("contains", "table.member$2dindex"));
    assert!(!calls("filtered", fused) && !calls("scan", fused));
    assert!(calls("filtered", "query.by$2dindex"));
}

#[test]
fn helpers_propagate_captured_and_argument_barriers() {
    assert_refused_with("helper_capture", "E-META-STRATIFY");
    assert_refused_with("helper_parameter", "E-META-STRATIFY");
}

#[test]
fn recursive_demand_must_stabilize_before_emitting_the_table() {
    assert_runs_zero("query_finite");
    assert_refused_with("query_unbounded", "E-META-CONVERGENCE");
}
