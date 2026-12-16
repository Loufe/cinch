mod common;

fn check_output(tag: &str, source: &str) -> Result<String, String> {
    let dir = common::project(tag, &[("Main.cinch", source)]);
    common::check_output(&dir, "Main.cinch")
}

#[test]
fn case_redundant_pattern_warnings_and_clean_matches() {
    // 1. Clean exhaustive matches produce zero redundant-pattern warnings.
    let out = check_output(
        "pat-use-clean",
        r#"
export main

safe-head: List Int -> Int
safe-head xs = case xs of
  [] -> 0
  x : [] -> x
  x : _ : _ -> x

pair-bool: Bool -> Bool -> Int
pair-bool a b = case (a, b) of
  (True, True) -> 1
  (True, False) -> 2
  (False, _) -> 3

lit-match: Int -> Int
lit-match n = case n of
  0 -> 10
  1 -> 20
  _ -> 30

main: Int
main = safe-head (1 : 2 : []) + pair-bool True False + lit-match 2
"#,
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
        r#"
export main

dup-some: Option Int -> Int
dup-some opt = case opt of
  Some x -> x
  Some _ -> 0
  None -> 1

wild-after-bool: Bool -> Int
wild-after-bool b = case b of
  True -> 1
  False -> 2
  _ -> 3

union-pair: Bool -> Bool -> Int
union-pair a b = case (a, b) of
  (True, True) -> 1
  (True, False) -> 2
  (False, _) -> 3
  (_, True) -> 4

main: Int
main = dup-some (Some 1) + wild-after-bool True + union-pair False True
"#,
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
        r#"
export main

list-as: List Int -> Int
list-as xs = case xs of
  [] -> 0
  _ : [] -> 1
  _ : _ : _ -> 2
  whole@(_ : _) -> case whole of
    [] -> 9
    y : _ -> y

dup-lit: Int -> Int
dup-lit n = case n of
  0 -> 1
  0 -> 2
  _ -> 3

dup-str: String -> Int
dup-str s = case s of
  "ok" -> 1
  "ok" -> 2
  _ -> 3

dup-unit: Unit -> Int
dup-unit u = case u of
  () -> 1
  () -> 2

main: Int
main = list-as (1 : []) + dup-lit 0 + dup-str "ok" + dup-unit ()
"#,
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
        r#"
export main

guard-first: Int -> Int
guard-first x = case x of
  n | n > 0 -> n
  n -> 0 - n

main: Int
main = guard-first 5
"#,
    )
    .expect("guarded row before catch-all must check cleanly");
    assert!(
        !clean_guard.contains("redundant"),
        "guarded earlier row must not make catch-all redundant; got:\n{clean_guard}",
    );

    let warn_guard = check_output(
        "pat-use-guard-after-cover",
        r#"
export main

guard-after: Option Int -> Int
guard-after opt = case opt of
  Some x -> x
  Some y | y > 0 -> y
  None -> 0

main: Int
main = guard-after (Some 3)
"#,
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
        r#"
export main

data Vec (n: Nat) a
  | VNil: Vec 0 a
  | VCons: forall (k: Nat). a -> Vec k a -> Vec (k + 1) a

head-vec1: Vec 1 Int -> Int
head-vec1 v = case v of
  VCons x _ -> x

main: Int
main = head-vec1 (VCons 42 VNil)
"#,
    )
    .expect("GADT VCons-only match on Vec 1 Int must be exhaustive");
    assert!(
        !gadt_clean.contains("redundant"),
        "VCons-only match on Vec 1 Int must produce no warnings; got:\n{gadt_clean}",
    );

    let gadt_redundant = check_output(
        "pat-use-gadt-wild",
        r#"
export main

data Vec (n: Nat) a
  | VNil: Vec 0 a
  | VCons: forall (k: Nat). a -> Vec k a -> Vec (k + 1) a

head-vec1-wild: Vec 1 Int -> Int
head-vec1-wild v = case v of
  VCons x _ -> x
  _ -> 0

main: Int
main = head-vec1-wild (VCons 42 VNil)
"#,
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
        r#"
#![deny-warnings]
export main

#[allow(redundant-pattern)]
f: Option Int -> Int
f opt = case opt of
  Some x -> x
  Some _ -> 0
  None -> 1

main: Int
main = f (Some 1)
"#,
    )
    .expect("#[allow(redundant-pattern)] must suppress warning even under #![deny-warnings]");
    assert!(
        !allowed.contains("unreachable pattern arm"),
        "#[allow(redundant-pattern)] must emit no redundant pattern warning; got:\n{allowed}",
    );

    // 2. `#![allow(redundant-pattern)]` suppresses module-wide under `#![deny-warnings]`.
    let mod_allowed = check_output(
        "pat-use-allow-mod",
        r#"
#![deny-warnings]
#![allow(redundant-pattern)]
export main

f: Bool -> Int
f b = case b of
  True -> 1
  False -> 2
  _ -> 3

main: Int
main = f True
"#,
    )
    .expect("#![allow(redundant-pattern)] must suppress warning module-wide");
    assert!(
        !mod_allowed.contains("redundant"),
        "module-level allow must suppress warning; got:\n{mod_allowed}",
    );

    // 3. `#[deny(redundant-pattern)]` turns the warning into a hard error.
    let denied_attr = check_output(
        "pat-use-deny-attr",
        r#"
export main

#[deny(redundant-pattern)]
f: Bool -> Int
f b = case b of
  True -> 1
  False -> 2
  _ -> 3

main: Int
main = f True
"#,
    )
    .expect_err("#[deny(redundant-pattern)] must fail compilation");
    assert!(
        denied_attr.contains("unreachable pattern arm") || denied_attr.contains("redundant-pattern"),
        "expected redundant-pattern error; got:\n{denied_attr}",
    );

    // 4. `#![deny-warnings]` turns the warning into a hard error.
    let denied_all = check_output(
        "pat-use-deny-warnings",
        r#"
#![deny-warnings]
export main

f: Option Int -> Int
f opt = case opt of
  Some x -> x
  Some _ -> 0
  None -> 1

main: Int
main = f (Some 1)
"#,
    )
    .expect_err("#![deny-warnings] must reject redundant-pattern");
    assert!(
        denied_all.contains("unreachable pattern arm") && denied_all.contains("deny-warnings"),
        "expected deny-warnings error; got:\n{denied_all}",
    );

    // 5. `#![profile "jpl"]` treats redundant-pattern as a hard error.
    let denied_jpl = check_output(
        "pat-use-deny-jpl",
        r#"
#![profile "jpl"]
export main

f: Bool -> Int
f b = case b of
  True -> 1
  False -> 2
  _ -> 3

main: Int
main = f True
"#,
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
        r#"
#![allow(redundant-pattern)]
export main

bad: Option Int -> Int
bad opt = case opt of
  Some x -> x
  Some y -> y + "type-error"
  None -> 0

main: Int
main = bad (Some 1)
"#,
        "Main.cinch",
    )
    .expect_err("type error inside unreachable case arm must still fail checking");
    assert!(
        bad_arm.contains("String") || bad_arm.contains("Int") || bad_arm.contains("mismatch"),
        "expected type error in unreachable arm; got:\n{bad_arm}",
    );

    // 2. Multi-clause function definitions reject union-covered clauses via Maranget U(P, q).
    let union_clause = common::source_frontend::check_sources(
        r#"
export main

f: Bool -> Bool -> Int
f True True = 1
f True False = 2
f False _ = 3
f _ True = 4

main: Int
main = f True False
"#,
        "Main.cinch",
    )
    .expect_err("multi-clause union-covered row (_, True) must fail as unreachable clause");
    assert!(
        union_clause.contains("unreachable clause"),
        "expected unreachable clause error; got:\n{union_clause}",
    );

    // 3. Multi-clause literal duplicate rejects.
    let lit_clause = common::source_frontend::check_sources(
        r#"
export main

g: Int -> Int
g 0 = 1
g 0 = 2
g _ = 3

main: Int
main = g 0
"#,
        "Main.cinch",
    )
    .expect_err("duplicate literal clause must fail as unreachable clause");
    assert!(
        lit_clause.contains("unreachable clause"),
        "expected unreachable clause error on literal duplicate; got:\n{lit_clause}",
    );

    // 4. Multi-clause guarded prior clause does NOT shadow later clauses.
    common::source_frontend::check_sources(
        r#"
export main

h: Int -> Int
h x | x > 0 = 1
h 5 = 2
h _ = 0

main: Int
main = h 5
"#,
        "Main.cinch",
    )
    .expect("guarded multi-clause prior row must not shadow subsequent clauses");
}
