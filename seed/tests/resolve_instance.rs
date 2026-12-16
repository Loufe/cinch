//! Slice 5: coherent prioritized `resolve instance` ladders and extending DAGs.

mod common;

use std::process::Command;

fn run_program(tag: &str, source: &str) -> i32 {
    let dir = common::project(tag, &[("Main.cinch", source)]);
    let exe = common::build(&dir, "Main.cinch", "prog").expect("build resolve-instance program");
    let out = Command::new(&exe)
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_RC_DEBUG", "1")
        .output()
        .expect("run resolve-instance program");
    out.status.code().expect("exit code")
}

#[test]
fn resolve_ladder_selects_clause_by_equality_guard() {
    let source = r#"
signature C policy a
  tag: a -> Int

data P
  | MkP: P

resolve instance C P a
  | unit: a ~ Unit => tag _ = 1
  | int: a ~ Int => tag _ = 2

main: Int
main = tag () * 10 + tag (3: Int)
"#;
    assert_eq!(run_program("resolve-guards", source), 12);
}

#[test]
fn explicit_instance_overrides_resolve_ladder() {
    let source = r#"
signature C policy a
  tag: a -> Int

data P
  | MkP: P

instance C_P_Int: C P Int
  tag _ = 9

resolve instance C P a
  | int: a ~ Int => tag _ = 1
  | unit: a ~ Unit => tag _ = 2

main: Int
main = tag (3: Int)
"#;
    assert_eq!(run_program("resolve-override", source), 9);
}

#[test]
fn resolve_ladder_falls_back_and_honors_relative_order() {
    let source = r#"
signature Mark a
  mark: a -> Int

instance Mark_Int: Mark Int
  mark _ = 5

signature C policy a
  tag: a -> Int

data P
  | MkP: P

resolve instance C P a
  | general: Mark a => tag _ = 1
  | special (before general): a ~ Int => tag _ = 9
  | unit: a ~ Unit => tag _ = 7

main: Int
main = tag () * 10 + tag (3: Int)
"#;
    assert_eq!(run_program("resolve-order", source), 79);
}

#[test]
fn resolve_extending_inherits_and_reorders_parent_clauses() {
    let source = r#"
signature Codec policy a
  tag: a -> Int

data Base
  | MkBase: Base
data App
  | MkApp: App

resolve instance Codec Base a
  | unit: a ~ Unit => tag _ = 4
  | int: a ~ Int => tag _ = 5

resolve instance Codec App a extending (Codec Base a)
  | special (before int): a ~ Int => tag _ = 9

use-base: (Codec Base a) => a -> Int
use-base x = tag x

use-app: (Codec App a) => a -> Int
use-app x = tag x

main: Int
main = use-base (1: Int) * 10 + use-app (1: Int)
"#;
    assert_eq!(run_program("resolve-extending", source), 59);
}

#[test]
fn resolve_ladder_cycle_is_rejected() {
    let source = r#"
signature C policy a
  tag: a -> Int

data P
  | MkP: P

resolve instance C P a
  | unit (before int): a ~ Unit => tag _ = 1
  | int (before unit): a ~ Int => tag _ = 2

main: Int
main = tag ()
"#;
    let dir = common::project("resolve-cycle", &[("Main.cinch", source)]);
    let err = common::build(&dir, "Main.cinch", "prog").expect_err("cycle must be rejected");
    assert!(err.contains("cycle"), "{err}");
}
