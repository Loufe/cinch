//! Slice 0b: strict `let` / `where` / `letrec` purity and explicit `do`
//! mutation sequencing.
//!
//! Verified against both the Rust seed and the Stage 3 self-hosted compiler via
//! `common::source_frontend`.

mod common;

use common::source_frontend::{check_sources, run_source};

fn expect_checks(name: &str, src: &str) {
    match check_sources(src, "<test>") {
        Ok(_) => {}
        Err(e) => panic!("{name}: expected program to check, got error: {e}"),
    }
}

fn expect_err(name: &str, src: &str, needles: &[&str]) {
    match check_sources(src, "<test>") {
        Ok(_) => panic!("{name}: expected compile error containing {needles:?}, but checked"),
        Err(e) => {
            let msg = e.to_string();
            for n in needles {
                assert!(
                    msg.contains(n),
                    "{name}: error {msg:?} does not contain {n:?}"
                );
            }
        }
    }
}

fn expect_run(name: &str, src: &str, expected: i32) {
    match run_source(src) {
        Ok(code) => assert_eq!(code, expected, "{name}: expected exit {expected}, got {code}"),
        Err(e) => panic!("{name}: compilation failed: {e}"),
    }
}

#[test]
fn user_effect_in_let_is_rejected() {
    expect_err(
        "user-effect-in-let",
        r#"
effect Counter
  tick: Unit -> [Counter] Int

bad: Unit -> [Counter] Int
bad _ =
  let x = tick () in
  x + 1

main: Int
main = 0
"#,
        &["a `let` or `where` binding must be pure"],
    );
}

#[test]
fn io_effect_in_where_is_rejected() {
    expect_err(
        "io-effect-in-where",
        r#"
effect Log
  emit-line: String -> [Log] Unit

bad: Unit -> [Log] Int
bad _ = result
  where
    u = emit-line "side effect in where"
    result = 7

main: Int
main = 0
"#,
        &["a `let` or `where` binding must be pure"],
    );
}

#[test]
fn effect_in_do_let_statement_is_rejected() {
    expect_err(
        "effect-in-do-let",
        r#"
effect Counter
  tick: Unit -> [Counter] Int

bad: Unit -> [Counter] Int
bad _ = do
  let x = tick ()
  x + 1

main: Int
main = 0
"#,
        &["a `let` statement in `do` must be pure"],
    );
}

#[test]
fn effect_in_letrec_value_binding_is_rejected() {
    expect_err(
        "effect-in-letrec",
        r#"
effect Counter
  tick: Unit -> [Counter] Int

bad: Unit -> [Counter] Int
bad _ =
  letrec
    f n = if n <= 0 then 0 else f (n - 1)
    x = tick ()
  in f x

main: Int
main = 0
"#,
        &["a `letrec` value binding must be pure"],
    );
}

#[test]
fn refset_in_let_is_rejected() {
    expect_err(
        "refset-in-let",
        r#"
bad: forall (r: Region). Mut r Nat -> Nat
bad m =
  let u = refSet m 4 in
  copyOut m

main: Int
main = 0
"#,
        &["cannot mutate a `Mut` borrow"],
    );
}

#[test]
fn refset_in_where_is_rejected() {
    expect_err(
        "refset-in-where",
        r#"
bad: forall (r: Region). Mut r Nat -> Nat
bad m = copyOut m
  where
    u = refSet m 4

main: Int
main = 0
"#,
        &["cannot mutate a `Mut` borrow"],
    );
}

#[test]
fn refset_in_do_let_is_rejected() {
    expect_err(
        "refset-in-do-let",
        r#"
bad: forall (r: Region). Mut r Nat -> Nat
bad m = do
  let u = refSet m 4
  copyOut m

main: Int
main = 0
"#,
        &["cannot mutate a `Mut` borrow"],
    );
}

#[test]
fn indirect_mut_helper_in_let_is_rejected() {
    expect_err(
        "indirect-mut-helper-in-let",
        r#"
bump: forall (r: Region). Mut r Nat -> Unit
bump m = do
  refSet m (copyOut m + 1)

bad: forall (r: Region). Mut r Nat -> Nat
bad m =
  let u = bump m in
  copyOut m

main: Int
main = 0
"#,
        &["cannot mutate a `Mut` borrow"],
    );
}

#[test]
fn closed_with_local_in_let_is_pure_and_runs() {
    expect_run(
        "closed-with-local-in-let",
        r#"
import data/machine (wrapping-add-i64)
import data/int (int-from-i64)

compute: Int
compute =
  let x = withLocal (10: I64) (\m -> do
        refSet m (wrapping-add-i64 (copyOut m) 32)
        copyOut m)
  in int-from-i64 x

main: Int
main = compute
"#,
        42,
    );
}

#[test]
fn lazy_memo_tilde_let_remains_allowed() {
    expect_run(
        "lazy-memo-tilde-let",
        r#"
compute: Int
compute =
  let ~thunk = 19 + 23 in
  thunk

main: Int
main = compute
"#,
        42,
    );
}

#[test]
fn do_sequencing_propagates_refset_post_write_facts_and_runs() {
    expect_checks(
        "do-refset-post-write-fact",
        r#"
set-small: forall (r: Region). Mut r Nat -> Fin 5
set-small m = do
  refSet m 3
  Fin (copyOut m) (by omega)

main: Int
main = 0
"#,
    );

    expect_run(
        "do-sequencing-order",
        r#"
import data/machine (wrapping-add-i64, wrapping-mul-i64)
import data/int (int-from-i64)

step: forall (r: Region). Mut r I64 -> I64 -> Unit
step m delta = do
  let cur = copyOut m
  refSet m (wrapping-add-i64 (wrapping-mul-i64 cur 2) delta)

main: Int
main =
  int-from-i64 (withLocal (3: I64) (\m -> do
    step m 1
    step m 4
    copyOut m))
"#,
        18,
    );
}

#[test]
fn do_tuple_bind_destructures_irrefutable_tuples() {
    expect_run(
        "do-tuple-bind",
        r#"
pair-io: forall r. Int -> [IO r] (Int, Int)
pair-io n = do
  pure (n, n + 2)

nested-io: forall r. Int -> [IO r] ((Int, Int), Int)
nested-io n = do
  (a, b) <- pair-io n
  pure ((a, b), a + b)

main: forall r. [IO r] Int
main = do
  ((x, y), _) <- nested-io 20
  pure (x + y)
"#,
        42,
    );
}
