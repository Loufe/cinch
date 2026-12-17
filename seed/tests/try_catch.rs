//! Slice 6: paired `try ... catch`, multi-error row discharge, partial arm
//! re-bubbling, and cleanup ordering before catch arms.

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
    let exe = common::build(&dir, "Main.cinch", "prog").expect("build try/catch program");
    let out = Command::new(&exe)
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_RC_DEBUG", "1")
        .output()
        .expect("run try/catch program");
    assert!(
        out.status.success() || out.status.code().is_some(),
        "program did not return an exit code"
    );
    out.status.code().expect("exit code")
}

#[test]
fn try_catch_dispatches_multiple_error_types_and_annotated_binders() {
    let source = r#"
import effect/throw (Throw, throw, try-result)
import data/result (Result, Ok, Err)

data ErrA
  | A

data ErrB
  | B: Int -> ErrB

run: Bool -> Int
run fail-a = try
    if fail-a then throw A else throw (B 7)
  catch
    A -> 41
    B n -> n + 1

run-annotated: Int
run-annotated = try
    throw (B 9)
  catch
    e: ErrB -> case e of
      B n -> n + 2

main: Int
main = run True + run False + run-annotated
"#;
    assert_eq!(run_program("try-catch-multi-error", source), 60);
}

#[test]
fn try_catch_partial_arms_keep_unmatched_throw() {
    let source = r#"
import effect/throw (Throw, throw, try-result)
import data/result (Result, Ok, Err)

data ErrA
  | A

data ErrB
  | B: Int -> ErrB

partial-a: Bool -> [Throw ErrB] Int
partial-a fail = try
    if fail then throw (B 4) else 8
  catch
    A -> 0

partial-b: Bool -> [Throw ErrB] Int
partial-b fail = try
    if fail then throw (B 5) else 8
  catch
    B 0 -> 99

main: Int
main =
  case try-result (partial-a True) of
    Ok v -> v
    Err (B n) ->
      case try-result (partial-b True) of
        Ok v2 -> v2
        Err (B m) -> n + m
"#;
    assert_eq!(run_program("try-catch-partial", source), 9);
}

#[test]
fn try_catch_runs_using_cleanup_before_catch_and_handles_inline_layout() {
    let source = r#"
import effect/throw (Throw, throw, try-result)
import data/result (Result, Ok, Err)
import data/mutable
import data/mutable/var

data ErrA
  | A

labeled: Bool -> Int
labeled fail = run-mut (do
  v <- var-new 0
  res <- try
    using x <- 1 with (\_ -> var-write v 7)
    if fail then throw A else 5
  catch
    A -> var-read v
  res)

inline-catch: Bool -> Int
inline-catch fail = try (if fail then throw A else 9) catch A -> 3

main: Int
main = labeled True + inline-catch False
"#;
    assert_eq!(run_program("try-catch-cleanup", source), 16);
}

#[test]
fn try_catch_rejects_untagged_binder_arm() {
    let source = r#"
import effect/throw (Throw, throw, try-result)
import data/result (Result, Ok, Err)

data ErrA
  | A

main: Int
main = try
    throw A
  catch
    e -> 1
"#;
    expect_err(
        "try-catch-untagged-binder",
        source,
        &["catch arm binder", "error type annotation"],
    );
}

#[test]
fn try_catch_binds_throw_site_without_importing_empty_trace() {
    let source = r#"
import effect/throw (Throw, throw, try-result, Trace, MkTrace, TraceSegment, MkTraceSegment)
import data/result (Result, Ok, Err)
import data/core (List, Nil, Cons)

run: Int
run = try
    throw (7: Int)
  catch
    e: Int with tr -> case tr of
      MkTrace segments -> case segments of
        Cons (MkTraceSegment _ 8 5) Nil -> e
        _ -> 0

main: Int
main = run
"#;
    assert_eq!(run_program("try-catch-trace-binder", source), 7);
}

#[test]
fn distinct_sites_in_one_function_select_their_own_coordinates() {
    let source = r#"
import effect/throw (Throw, throw, try-result, Trace, MkTrace, TraceSegment, MkTraceSegment)
import data/result (Result, Ok, Err)
import data/core (List, Nil, Cons)

choose: Int -> [Throw Int] Int
choose x = case x of
  0 -> throw x
  _ -> throw x

position: Int -> Int
position x = try
    choose x
  catch
    e: Int with tr -> case tr of
      MkTrace sites -> case sites of
        Cons (MkTraceSegment _ 8 8) _ -> 2
        Cons (MkTraceSegment _ 9 8) _ -> 5
        _ -> 0

main: Int
main = case position 0 of
  2 -> position 1
  _ -> 0
"#;
    assert_eq!(run_program("try-catch-distinct-sites", source), 5);
}

#[test]
fn partial_catch_keeps_the_origin_and_callers_in_unwind_order() {
    let source = r#"
import effect/throw (Throw, throw, try-result, Trace, MkTrace, TraceSegment, MkTraceSegment)
import data/result (Result, Ok, Err)
import data/core (List, Nil, Cons)

data Fault
  | Bad: Int -> Fault

leaf: Int -> [Throw Fault] Int
leaf n = throw (Bad n)

middle: Int -> [Throw Fault] Int
middle n = try
    leaf n
  catch
    Bad 0 -> 42

main: Int
main = try
    middle 9
  catch
    Bad n with tr -> case tr of
      MkTrace sites -> case sites of
        Cons (MkTraceSegment _ 10 _) (Cons (MkTraceSegment _ 14 _) (Cons (MkTraceSegment _ 20 _) Nil)) -> n
        _ -> 0
"#;
    assert_eq!(run_program("try-catch-forward-trace", source), 9);
}

#[test]
fn mutual_recursion_folds_complete_cycles_across_a_partial_catch() {
    let source = r#"
import effect/throw (Throw, throw, try-result, Trace, MkTrace, TraceSegment, MkTraceSegment, RepeatedFrames)
import data/result (Result, Ok, Err)
import data/core (List, Nil, Cons)

data Fault
  | Bad: Int -> Fault

#[diverges]
ping: Int -> [Throw Fault] Int
ping n = if n == 0 then throw (Bad 7) else do
  x <- pong (n - 1)
  pure (x + 1)

#[diverges]
pong: Int -> [Throw Fault] Int
pong n = do
  x <- ping (n - 1)
  pure (x + 1)

#[diverges]
forward: Int -> [Throw Fault] Int
forward n = try
    ping n
  catch
    Bad 0 -> 0

main: Int
main = try
    forward 40
  catch
    Bad n with tr -> case tr of
      MkTrace sites -> case sites of
        Cons (MkTraceSegment _ 11 _) (Cons (MkTraceSegment _ 18 _) (Cons (MkTraceSegment _ 12 _) rest)) -> case rest of
          Cons (RepeatedFrames 2 18) (Cons (MkTraceSegment _ 18 _) (Cons (MkTraceSegment _ 12 _) callers)) -> case callers of
            Cons (MkTraceSegment _ 24 _) (Cons (MkTraceSegment _ 30 _) Nil) -> n
            _ -> 0
          _ -> 0
        _ -> 0
"#;
    assert_eq!(run_program("try-catch-recursive", source), 7);
}

#[test]
fn trace_and_redact_attributes_are_accepted() {
    let source = r#"
data HiddenSecret
  | MkHiddenSecret

#[trace]
checked: Int -> Int
checked x = x

#[redact]
hidden: HiddenSecret -> Int
hidden _ = 0

main: Int
main = checked 0
"#;
    assert_eq!(run_program("try-catch-trace-redact-attrs", source), 0);
}

#[test]
fn throwable_class_has_default_instance() {
    let source = r#"
import effect/throw (Throwable, throwable-tag)

main: Int
main = case throwable-tag (7: Int) of
  name -> if name == "error" then 0 else 1
"#;
    assert_eq!(run_program("try-catch-throwable-default", source), 0);
}

#[test]
fn throw_checks_the_payload_of_a_constrained_operation() {
    let source = r#"
import effect/throw (Throw, throw)

data MULT Resource
  | Token: Int -> Resource

data Fault
  | Bad: Resource -> Fault

fail: Int -> [Throw Fault] Int
fail n = throw (Bad (Token n))
"#;
    check_sources(&source.replace("MULT ", ""), "throw-many")
        .expect("an ordinary value inside an error is legal");
    for (name, mult) in [("throw-linear", "%1"), ("throw-affine", "%aff")] {
        expect_err(name, &source.replace("MULT", mult), &["throw requires a %many value type"]);
    }
}

#[test]
fn try_throw_forwards_the_error_dictionary() {
    let source = r#"
import effect/throw
import data/core (Result, Ok, Err)

data Fault
  | Broken: Int -> Fault

lift: forall e. Throwable e => Result e Int -> [Throw e] Int
lift result = try-throw result

run: Result Fault Int -> Int
run result = try
    lift result
  catch
    Broken n -> n

main: Int
main = run (Ok 3) + run (Err (Broken 4))
"#;
    assert_eq!(run_program("try-throw-evidence", source), 7);
}

#[test]
fn metadata_is_cold_and_keeps_the_original_abort() {
    let source = r#"
import effect/throw
import data/core (List, Nil, Cons)
import data/serde

data Problem
  | Broken: Int -> Problem

data Context
  | Account: I64 -> Context

extend AttachmentValue | AccountValue Context

instance Serialize_Context: Serialize Context
  serialize-into sink context = case context of Account n -> sink.ser-i64 n

instance Throwable_Context: Throwable Context
  throwable-attachment value = attachment "Main.Context" AccountValue value

#[noinline]
recipe: I64 -> Context
recipe id = try
    throw (Broken 3)
  catch
    Broken _ -> Account id

#[noinline]
operation: I64 -> Bool -> [Throw Problem] Int
operation id fail = do
  meta (recipe id)
  if fail then throw (Broken 9) else 5

run: Bool -> Int
run fail = try
    operation 41 fail
  catch
    Broken n with tr -> case tr of
      MkTrace (Cons (MkTraceSegment _ _ _) (Cons (Metadata entry) (Cons (MkTraceSegment _ _ _) Nil))) -> case attachment-value entry of
        Some (AccountValue (Account 41)) -> n
        _ -> 1
      _ -> 2

main: Int
main = run False + run True
"#;
    let dir = common::project("cold-metadata", &[("Main.cinch", source)]);
    let exe = common::build(&dir, "Main.cinch", "prog").expect("build cold metadata");
    let out = Command::new(exe).env("CINCH_LEAK_CHECK", "1").env("CINCH_RC_DEBUG", "1").output().unwrap();
    assert_eq!(out.status.code(), Some(14), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stderr).contains("leaked=0"));
    let ir = std::fs::read_to_string(dir.join("prog.ll")).expect("read emitted IR");
    let mut calls = 0;
    for unit in ir.split("\ndefine ").skip(1) {
        let Some((header, body)) = unit.split_once('\n') else { continue };
        if !header.contains("operation") { continue; }
        let mut guard = false;
        let mut abort_label = None;
        let mut in_abort = false;
        for line in body.lines().take_while(|line| !line.starts_with('}')) {
            let line = line.trim();
            if let Some(label) = line.strip_suffix(':') {
                in_abort = abort_label == Some(label);
            } else if line.contains("call ") {
                if line.contains("cinch_ev_begin_attachment") || line.contains("evBeginAttachment") {
                    guard = true;
                } else if line.contains("recipe") {
                    calls += 1;
                    assert!(in_abort, "metadata outside abort guard: {line}");
                }
            } else if guard && line.starts_with("br i1 ") {
                abort_label = line.split_once("label %").and_then(|(_, s)| s.split_once(',')).map(|(l, _)| l);
                guard = false;
            }
        }
    }
    assert_ne!(calls, 0, "expected the non-inlined metadata builder");
    common::cleanup(&dir);
}

#[test]
fn metadata_rejects_effects_and_restricted_payloads() {
    let source = r#"
import effect/throw

data MULT Resource
  | Token: Int -> Resource

run: Int -> [Throw Int] Int
run n = do
  meta (Token n)
  throw n
"#;
    check_sources(&source.replace("MULT ", ""), "meta-many").expect("ordinary metadata");
    for (name, mult) in [("meta-linear", "%1"), ("meta-affine", "%aff")] {
        expect_err(name, &source.replace("MULT", mult), &["meta requires a %many value type"]);
    }
    let capture = r#"
import effect/throw

data MULT Resource
  | Token: Int -> Resource

consume: Resource %1 -> Int
consume token = case token of Token n -> n

run: Resource %1 -> [Throw Int] Int
run token = do
  meta (consume token)
  throw 1
"#;
    for (name, mult) in [("meta-linear-capture", "%1"), ("meta-affine-capture", "%aff")] {
        expect_err(name, &capture.replace("MULT", mult).replace("%1 ->", &format!("{mult} ->")), &["meta cannot capture"]);
    }
    let pure = source.replace("[Throw Int] Int", "Int").replace("throw n", "n");
    expect_err("meta-restricted-pure-rest", &pure.replace("MULT", "%aff"), &["meta requires a %many value type"]);
    let effectful = source.replace("MULT ", "").replace("(Token n)", "(if n == 1 then throw n else Token n)");
    expect_err("meta-effectful", &effectful, &["must be pure", "effect row", "effects"]);
}

#[test]
fn typed_metadata_filters_by_constructor_and_preserves_unwind_order() {
    let source = r#"
import data/trace as trace
import data/core (List, Nil, Cons)
import data/option
import effect/throw

data Context
  | Account: Int -> Context

extend AttachmentValue | AccountValue Context | Unrelated Int

instance ReadContext: trace/FromAttachment Context
  from-attachment value = case value of
    AccountValue context -> Some context
    _ -> None

entry: AttachmentValue -> TraceSegment
entry value = Metadata (MkAttachment "same-key" value (\sink -> sink.ser-unit ()))

main: Int
main =
  let tr = MkTrace [entry (AccountValue (Account 3)), Metadata RedactedAttachment, entry (Unrelated 9), entry (AccountValue (Account 7))] in
  case trace/metas @Context tr of
    Cons (Account a) (Cons (Account b) Nil) -> a * 10 + b
    _ -> 0
"#;
    assert_eq!(run_program("typed-metadata", source), 37);
}
