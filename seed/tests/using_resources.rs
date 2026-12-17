//! Slice 4: `using`, `Dispose`, and scoped resource cleanup.
//!
//! Routed through `common::source_frontend` and `common::build` so the seed
//! and the self-hosted Stage 3 compiler share the same path matrix: normal
//! exit, early `Throw`, early `%1` consumption plus `Throw`, nested LIFO
//! cleanup, default `Dispose`, and continuing-branch mismatch refusal.

mod common;

use common::source_frontend::check_sources;
use std::process::Command;

fn expect_err(name: &str, src: &str, needles_any: &[&str]) {
    match check_sources(src, name) {
        Ok(()) => panic!("{name}: expected a compile error matching one of {needles_any:?}, but checked"),
        Err(e) => assert!(
            needles_any.iter().any(|n| e.contains(n)),
            "{name}: error {e:?} did not contain any of {needles_any:?}"
        ),
    }
}

fn run_program(tag: &str, source: &str) -> i32 {
    let dir = common::project(tag, &[("Main.cinch", source)]);
    let exe = common::build(&dir, "Main.cinch", "prog").expect("build using program");
    let out = Command::new(&exe)
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_RC_DEBUG", "1")
        .output()
        .expect("run using program");
    assert!(
        out.status.success() || out.status.code().is_some(),
        "program did not return an exit code"
    );
    out.status.code().expect("exit code")
}

#[test]
fn using_runs_normal_cleanup_in_lifo_order() {
    let source = r#"
import data/mutable
import data/mutable/var

main: Int
main =
  run-mut (do
    step <- var-new 0
    order <- var-new 0
    _ <- do
      using a <- 1 with (\_ -> do
        seen <- var-read step
        var-write order seen)
      using b <- 2 with (\_ -> var-write step 1)
      0
    var-read order)
"#;
    assert_eq!(run_program("using-lifo", source), 1);
}

#[test]
fn using_runs_cleanup_on_early_throw() {
    let source = r#"
import effect/throw
import data/result
import data/mutable
import data/mutable/var

main: Int
main =
  run-mut (do
    v <- var-new 0
    res <- try-result (do
      using x <- 1 with (\_ -> var-write v 1)
      throw (7: Int)
      0)
    case res of
      Ok _ -> 100
      Err _ -> var-read v)
"#;
    assert_eq!(run_program("using-early-throw", source), 1);
}

#[test]
fn using_elides_cleanup_after_early_consume_before_throw() {
    let source = r#"
import effect/throw
import data/result
import data/mutable
import data/mutable/var

data %1 Res
  | MkRes: Int -> Res

consume-res: Res %1 -> Unit
consume-res r = case r of MkRes _ -> ()

main: Int
main =
  run-mut (do
    v <- var-new 0
    res <- try-result (do
      using x <- MkRes 5 with (\r -> case r of MkRes _ -> var-write v 1)
      consume-res x
      throw (7: Int)
      0)
    case res of
      Ok _ -> 100
      Err _ -> var-read v)
"#;
    assert_eq!(run_program("using-early-consume-throw", source), 0);
}

#[test]
fn partial_rethrow_preserves_only_completed_unwind_cleanups_in_lifo_order() {
    let source = r#"
import effect/throw
import data/result (Result, Ok, Err)
import data/core (List, Nil, Cons)

data Fault
  | Bad: Int -> Fault
  | Other: Fault

data %1 Res
  | MkRes: Int -> Res

consume: Res %1 -> Unit
consume r = case r of MkRes _ -> ()

work: Int -> [Throw Fault] Int
work n = do
  using outer <- 1 with (\_ -> ())
  using early <- MkRes n with consume
  consume early
  using inner <- 2 with (\_ -> ())
  throw (Bad n)

forward: Int -> [Throw Fault] Int
forward n =
  try
    work n
  catch
    Other -> 0

main: Int
main =
  try
    forward 7
  catch
    Other -> 0
    Bad n with tr -> case tr of
      MkTrace sites -> case sites of
        Cons (MkTraceSegment _ 22 _) (Cons (CleanupReceipt _ 21 3) (Cons (CleanupReceipt _ 18 3) callers)) -> case callers of
          Cons (MkTraceSegment _ 27 _) (Cons (MkTraceSegment _ 34 _) Nil) -> n
          _ -> 0
        _ -> 0
"#;
    assert_eq!(run_program("using-receipts", source), 7);
}

#[test]
fn using_accepts_default_dispose_instance() {
    let source = r#"
data Res
  | MkRes: Int -> Res

instance Dispose_Res: Dispose Res e
  dispose r = case r of MkRes _ -> ()

main: Int
main = do
  using x <- MkRes 1
  0
"#;
    check_sources(source, "using-default-dispose").expect("default Dispose cleanup checks");
}

#[test]
fn using_rejects_continuing_branch_consumption_mismatch() {
    let source = r#"
import data/mutable
import data/mutable/var

data %1 Res
  | MkRes: Int -> Res

consume-res: Res %1 -> Unit
consume-res r = case r of MkRes _ -> ()

main: Int
main =
  run-mut (do
    using x <- MkRes 1 with consume-res
    if True then consume-res x else ()
    0)
"#;
    expect_err(
        "using-branch-mismatch",
        source,
        &["using resource", "continuing paths"],
    );
}

#[test]
fn using_checks_the_generated_cleanup_call() {
    for (name, close, expected) in [
        ("argument", "close-bool", "Bool"),
        ("result", "(\\_ -> (3: Int))", "Unit"),
        ("abort", "(\\_ -> throw (7: Int))", "Direct"),
    ] {
        let src = format!(r#"
import effect/throw
close-bool: Bool -> Unit
close-bool _ = ()

main: Int
main = do
  using value <- (5: Int) with {close}
  0
"#);
        expect_err(&format!("using-invalid-{name}"), &src, &[expected]);
    }
}

#[test]
fn bracket_distinguishes_acquisition_body_and_commit_failures() {
    let source = r#"
import effect/dispose (bracket)
import effect/throw
import data/result
import data/mutable
import data/mutable/var

data %1 Resource
  | Open: Int -> Resource

attempt: Int -> Int
attempt phase = run-mut (do
  log <- var-new (0: Int)
  result <- try-result (bracket
    (if phase == 1 then throw (1: Int) else Open 42)
    (\r -> case r of Open _ -> var-modify log (\n -> n * 10 + 3))
    (\r -> case r of
      Open _ -> do
        var-modify log (\n -> n * 10 + 2)
        if phase == 3 then throw (3: Int) else pure ())
    (\_ -> if phase == 2 then throw (2: Int) else pure (7: Int)))
  seen <- var-read log
  case result of
    Ok value -> if phase == 0 && value == 7 && seen == 2 then 1 else 0
    Err e -> if e == phase && seen == (if phase == 1 then 0 else if phase == 2 then 3 else 2) then 1 else 0)

main: Int
main = attempt 0 + 2 * attempt 1 + 4 * attempt 2 + 8 * attempt 3
"#;
    assert_eq!(run_program("bracket-exits", source), 15);
}

#[test]
fn unwind_cleanup_can_handle_a_nested_throw_without_losing_the_original() {
    let source = r#"
import effect/throw
import data/result
import data/mutable
import data/mutable/var

main: Int
main = run-mut (do
  log <- var-new (0: Int)
  result <- try-result (do
    using x <- 1 with (\_ -> do
      inner <- try-result (do
        throw (3: Int)
        0)
      case inner of
        Err n -> var-write log n
        Ok _ -> var-write log 9)
    throw (7: Int)
    0)
  seen <- var-read log
  case result of
    Ok _ -> 0
    Err n -> n * 10 + seen)
"#;
    assert_eq!(run_program("using-nested-abort", source), 73);
}
