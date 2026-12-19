mod common;

fn check_output(tag: &str, source: &str) -> Result<String, String> {
    let dir = common::project(tag, &[("Main.cinch", source)]);
    common::check_output(&dir, "Main.cinch")
}

#[test]
fn default_adt_columns_leave_later_patterns_decisive() {
    let source = common::cinch_corpus::source("pattern_usefulness", "default_adt_columns");
    let out = check_output("pat-use-default-adt", source).expect("the matches are exhaustive");
    assert_eq!(out.matches("unreachable pattern arm").count(), 1, "{out}");
    assert_eq!(common::source_frontend::run_source(source).unwrap(), 19);
}

#[test]
fn case_redundant_pattern_warnings_and_clean_matches() {
    // 1. Clean exhaustive matches produce zero redundant-pattern warnings.
    let out = check_output(
        "pat-use-clean",
        common::cinch_corpus::source("pattern_usefulness", "case_redundant_pattern_warnings_and_clean_matches"),
    )
    .expect("clean exhaustive matches must pass");
    assert!(
        !out.contains("redundant"),
        "clean exhaustive matches must not warn; got:\n{out}",
    );

    // 2. Redundant `case` arms emit `redundant-pattern` warnings on constructor duplicates,
    // wildcard-after-complete-signature, and union-covered rows across tuple columns.
    let out = check_output(
        "pat-use-union-tuple",
        common::cinch_corpus::source("pattern_usefulness", "case_redundant_pattern_warnings_and_clean_matches_2"),
    )
    .expect("warnings alone should still succeed without deny-warnings");
    assert!(
        out.contains("unreachable pattern arm"),
        "expected redundant-pattern warnings; got:\n{out}",
    );
    let warn_count = out.matches("unreachable pattern arm").count();
    assert!(
        warn_count >= 3,
        "expected at least 3 redundant-pattern warnings (dup-some, wild-after-bool, union-pair); got {warn_count}:\n{out}",
    );

    // 3. Nested lists, As-patterns, Unit, and String/Int duplicate literals.
    let out = check_output(
        "pat-use-as-unit-lit",
        common::cinch_corpus::source("pattern_usefulness", "case_redundant_pattern_warnings_and_clean_matches_3"),
    )
    .expect("redundant pattern warnings should pass by default");
    let warn_count = out.matches("unreachable pattern arm").count();
    assert!(
        warn_count >= 4,
        "expected >= 4 redundant-pattern warnings across As/Int/String/Unit; got {warn_count}:\n{out}",
    );
}

#[test]
fn case_guards_and_gadt_index_refutation() {
    // 1. Guarded earlier row does NOT shadow subsequent unguarded/guarded rows,
    // while a guarded row AFTER an unguarded covering row IS redundant.
    let clean_guard = check_output(
        "pat-use-guard-clean",
        common::cinch_corpus::source("pattern_usefulness", "case_guards_and_gadt_index_refutation"),
    )
    .expect("guarded row before catch-all must check cleanly");
    assert!(
        !clean_guard.contains("redundant"),
        "guarded earlier row must not make catch-all redundant; got:\n{clean_guard}",
    );

    let warn_guard = check_output(
        "pat-use-guard-after-cover",
        common::cinch_corpus::source("pattern_usefulness", "case_guards_and_gadt_index_refutation_2"),
    )
    .expect("guarded row after unguarded cover warns without failing");
    assert!(
        warn_guard.contains("unreachable pattern arm"),
        "guarded row after covering row must warn as redundant; got:\n{warn_guard}",
    );

    // 2. GADT index-refuted constructors: VNil has type `Vec 0 a`, which is refuted
    // when scrutinizing `Vec 1 Int`. Thus `VCons _ _` alone is complete and a trailing `_`
    // is detected as redundant under GADT-refined active constructors.
    let gadt_clean = check_output(
        "pat-use-gadt-clean",
        common::cinch_corpus::source("pattern_usefulness", "case_guards_and_gadt_index_refutation_3"),
    )
    .expect("GADT VCons-only match on Vec 1 Int must be exhaustive");
    assert!(
        !gadt_clean.contains("redundant"),
        "VCons-only match on Vec 1 Int must produce no warnings; got:\n{gadt_clean}",
    );

    let gadt_redundant = check_output(
        "pat-use-gadt-wild",
        common::cinch_corpus::source("pattern_usefulness", "case_guards_and_gadt_index_refutation_4"),
    )
    .expect("redundant trailing wildcard on Vec 1 Int warns cleanly");
    assert!(
        gadt_redundant.contains("unreachable pattern arm"),
        "trailing wildcard after GADT VCons on Vec 1 Int must warn as redundant; got:\n{gadt_redundant}",
    );
}

#[test]
fn lint_controls_allow_deny_warnings_and_jpl() {
    // 1. `#[allow(redundant-pattern)]` suppresses warning even under `#![deny-warnings]`.
    let allowed = check_output(
        "pat-use-allow-decl",
        common::cinch_corpus::source("pattern_usefulness", "lint_controls_allow_deny_warnings_and_jpl"),
    )
    .expect("#[allow(redundant-pattern)] must suppress warning even under #![deny-warnings]");
    assert!(
        !allowed.contains("unreachable pattern arm"),
        "#[allow(redundant-pattern)] must emit no redundant pattern warning; got:\n{allowed}",
    );

    // 2. `#![allow(redundant-pattern)]` suppresses module-wide under `#![deny-warnings]`.
    let mod_allowed = check_output(
        "pat-use-allow-mod",
        common::cinch_corpus::source("pattern_usefulness", "lint_controls_allow_deny_warnings_and_jpl_2"),
    )
    .expect("#![allow(redundant-pattern)] must suppress warning module-wide");
    assert!(
        !mod_allowed.contains("redundant"),
        "module-level allow must suppress warning; got:\n{mod_allowed}",
    );

    // 3. `#[deny(redundant-pattern)]` turns the warning into a hard error.
    let denied_attr = check_output(
        "pat-use-deny-attr",
        common::cinch_corpus::source("pattern_usefulness", "lint_controls_allow_deny_warnings_and_jpl_3"),
    )
    .expect_err("#[deny(redundant-pattern)] must fail compilation");
    assert!(
        denied_attr.contains("unreachable pattern arm") || denied_attr.contains("redundant-pattern"),
        "expected redundant-pattern error; got:\n{denied_attr}",
    );

    // 4. `#![deny-warnings]` turns the warning into a hard error.
    let denied_all = check_output(
        "pat-use-deny-warnings",
        common::cinch_corpus::source("pattern_usefulness", "lint_controls_allow_deny_warnings_and_jpl_4"),
    )
    .expect_err("#![deny-warnings] must reject redundant-pattern");
    assert!(
        denied_all.contains("unreachable pattern arm") && denied_all.contains("deny-warnings"),
        "expected deny-warnings error; got:\n{denied_all}",
    );

    // 5. `#![profile "jpl"]` treats redundant-pattern as a hard error.
    let denied_jpl = check_output(
        "pat-use-deny-jpl",
        common::cinch_corpus::source("pattern_usefulness", "lint_controls_allow_deny_warnings_and_jpl_5"),
    )
    .expect_err("jpl profile must reject redundant-pattern");
    assert!(
        denied_jpl.contains("unreachable pattern arm") || denied_jpl.contains("redundant-pattern"),
        "expected redundant-pattern error under jpl profile; got:\n{denied_jpl}",
    );
}

#[test]
fn unreachable_case_arm_still_typechecks_and_multi_clause_maranget_parity() {
    // 1. Soundness: even when an arm is shadowed/redundant (and even with `allow`),
    // its body MUST still be typechecked so type errors in dead arms are never silently ignored.
    let bad_arm = common::source_frontend::check_sources(
        common::cinch_corpus::source("pattern_usefulness", "unreachable_case_arm_still_typechecks_and_multi_clause_maranget_parity"),
        "Main.cinch",
    )
    .expect_err("type error inside unreachable case arm must still fail checking");
    assert!(
        bad_arm.contains("String") || bad_arm.contains("Int") || bad_arm.contains("mismatch"),
        "expected type error in unreachable arm; got:\n{bad_arm}",
    );

    // 2. Multi-clause function definitions reject union-covered clauses via Maranget U(P, q).
    let union_clause = common::source_frontend::check_sources(
        common::cinch_corpus::source("pattern_usefulness", "unreachable_case_arm_still_typechecks_and_multi_clause_maranget_parity_2"),
        "Main.cinch",
    )
    .expect_err("multi-clause union-covered row (_, True) must fail as unreachable clause");
    assert!(
        union_clause.contains("unreachable clause"),
        "expected unreachable clause error; got:\n{union_clause}",
    );

    // 3. Multi-clause literal duplicate rejects.
    let lit_clause = common::source_frontend::check_sources(
        common::cinch_corpus::source("pattern_usefulness", "unreachable_case_arm_still_typechecks_and_multi_clause_maranget_parity_3"),
        "Main.cinch",
    )
    .expect_err("duplicate literal clause must fail as unreachable clause");
    assert!(
        lit_clause.contains("unreachable clause"),
        "expected unreachable clause error on literal duplicate; got:\n{lit_clause}",
    );

    // 4. Multi-clause guarded prior clause does NOT shadow later clauses.
    common::source_frontend::check_sources(
        common::cinch_corpus::source("pattern_usefulness", "unreachable_case_arm_still_typechecks_and_multi_clause_maranget_parity_4"),
        "Main.cinch",
    )
    .expect("guarded multi-clause prior row must not shadow subsequent clauses");
}
