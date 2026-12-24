//! Regression tests for GitHub issue #342 and general static thunk elimination:
//! - `data/bool.(&&)` and `data/bool.(||)` take a suspended `[] Bool` thunk as
//!   their second parameter (`Bool -> [] Bool -> Bool`) and must never be
//!   lowered as strict bitwise `and`/`or` over the thunk closure pointer.
//! - On Stage 3, `partial-eval` statically specializes and eliminates
//!   `thunk-force (thunk-delay ...)` across arbitrary user-defined and stdlib
//!   functions with suspended `[..ef] a` parameters—avoiding thunk closure
//!   allocation altogether and lowering pure cheap arms directly to branchless
//!   SSA `select i1`.
//!
//! Every case runs through `common::drive` (covering both the Rust seed and
//! the self-hosted Stage 3 compiler under `tooling/run-stage-targets.sh`)
//! with `CINCH_RC_DEBUG=1` and `CINCH_LEAK_CHECK=1`.

mod common;

use cinch::driver::Mode;
use std::process::Command;

fn definition<'a>(ir: &'a str, needle: &str) -> Option<&'a str> {
    ir.split("\ndefine ")
        .find(|part| part.lines().next().is_some_and(|header| header.contains(needle)))
        .and_then(|part| part.split_once("\n}").map(|(body, _)| body))
}

fn build_and_run_leak_checked(case: &str) -> String {
    let src = common::cinch_corpus::source("bool_short_circuit", case);
    let dir = common::project(case, &[("Main.cinch", src)]);
    let exe = dir.join("main");
    let code = common::drive(Mode::Build, &dir, "Main.cinch", Some(exe.clone()))
        .unwrap_or_else(|e| panic!("{case}: build failed: {e}"));
    assert_eq!(code, 0, "{case}: build exit code");

    let out = Command::new(&exe)
        .env("CINCH_RC_DEBUG", "1")
        .env("CINCH_LEAK_CHECK", "1")
        .output()
        .expect("run built executable");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{case}: expected exit code 0; stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("leaked=0"),
        "{case}: expected zero leaks; stderr:\n{stderr}"
    );

    let ll = dir.join("main.ll");
    let ir_code = common::drive(Mode::EmitIr, &dir, "Main.cinch", Some(ll.clone()))
        .unwrap_or_else(|e| panic!("{case}: emit-ir failed: {e}"));
    assert_eq!(ir_code, 0, "{case}: emit-ir exit code");
    let ir = std::fs::read_to_string(&ll).expect("read emitted IR");
    common::cleanup(&dir);
    ir
}

#[test]
fn issue_342_prefix_bool_operators_evaluate_truth_table() {
    build_and_run_leak_checked("issue_342_truth_table");
}

#[test]
fn issue_342_short_circuit_partial_and_higher_order_calls_skip_suspended_rhs() {
    build_and_run_leak_checked("issue_342_short_circuit_and_higher_order");
}

#[test]
fn issue_342_capturing_thunks_do_not_leak_on_short_circuit_or_forced_paths() {
    build_and_run_leak_checked("issue_342_perceus_captures");
}

#[test]
fn general_thunk_elimination_elides_closures_and_emits_branchless_select_on_stage3() {
    let ir = build_and_run_leak_checked("general_thunk_elimination");
    if common::external_frontend::configured().unwrap().is_some() {
        let guard_fn = definition(&ir, "branchless$2dguard$2dsample\"")
            .expect("expected branchless-guard-sample definition in Stage 3 IR");
        assert!(
            (guard_fn.contains("select i1 ") || guard_fn.contains("phi i64 [ %arg1,"))
                && !guard_fn.contains("guard$2di64")
                && !guard_fn.contains("alloc.closure")
                && !guard_fn.contains(".closure")
                && !guard_fn.contains("__apply"),
            "expected user-defined guard-i64 with pure scalar rhs to eliminate thunk and inline cleanly:\n{guard_fn}"
        );

        let or_fn = definition(&ir, "branchless$2dprefix$2dor$2dsample\"")
            .expect("expected branchless-prefix-or-sample definition in Stage 3 IR");
        assert!(
            (or_fn.contains("select i1 ") || or_fn.contains("phi i64 "))
                && !or_fn.contains("alloc.closure")
                && !or_fn.contains(".closure")
                && !or_fn.contains("data/bool.||")
                && !or_fn.contains("__apply"),
            "expected prefix (||) with pure Bool rhs to eliminate thunk and lower cleanly:\n{or_fn}"
        );

        let fallback_fn = definition(&ir, "capturing$2doption$2dfallback#b\"")
            .or_else(|| definition(&ir, "capturing$2doption$2dfallback\""))
            .expect("expected capturing-option-fallback definition in Stage 3 IR");
        assert!(
            !fallback_fn.contains("alloc.closure") && !fallback_fn.contains("__apply"),
            "expected polymorphic or-else with heap-capturing fallback to eliminate thunk closure allocation:\n{fallback_fn}"
        );

        // Verify clang -O2 folds both pure scalar functions to single-block branchless `select i1` / arithmetic.
        let dir = common::project("thunk_elim_o2", &[]);
        let raw_ll = dir.join("raw.ll");
        let opt_ll = dir.join("opt.ll");
        std::fs::write(&raw_ll, &ir).expect("write raw IR");
        let clang = std::env::var("CINCH_CLANG").unwrap_or_else(|_| "clang".into());
        let opt = Command::new(&clang)
            .args(["-O2", "-S", "-emit-llvm"])
            .arg(&raw_ll)
            .arg("-o")
            .arg(&opt_ll)
            .output()
            .expect("run clang -O2");
        assert!(
            opt.status.success(),
            "clang -O2 failed: {}",
            String::from_utf8_lossy(&opt.stderr)
        );
        let o2 = std::fs::read_to_string(&opt_ll).expect("read -O2 IR");
        common::cleanup(&dir);

        let guard_o2 = definition(&o2, "branchless$2dguard$2dsample\"")
            .expect("expected branchless-guard-sample in -O2 IR");
        assert!(
            guard_o2.contains("select i1 ") && !guard_o2.contains("\nbr "),
            "expected branchless select i1 with zero branches in -O2 IR:\n{guard_o2}"
        );
        let or_o2 = definition(&o2, "branchless$2dprefix$2dor$2dsample\"")
            .expect("expected branchless-prefix-or-sample in -O2 IR");
        assert!(
            !or_o2.contains("\nbr ") && !or_o2.contains("call "),
            "expected branchless single-block boolean arithmetic in -O2 IR:\n{or_o2}"
        );
    }
}
