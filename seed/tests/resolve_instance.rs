//! Slice 5: coherent prioritized `resolve instance` ladders and extending DAGs.

mod common;

use std::process::Command;

fn run_program(tag: &str, source: &str) -> i32 {
    let dir = common::project(tag, &[("Main.cinch", source)]);
    run_project(&dir)
}

fn run_project(dir: &std::path::Path) -> i32 {
    let exe = common::build(&dir, "Main.cinch", "prog").expect("build resolve-instance program");
    let out = Command::new(&exe)
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_RC_DEBUG", "1")
        .output()
        .expect("run resolve-instance program");
    out.status.code().expect("exit code")
}

#[test]
fn resolve_rejects_negative_cycles_even_without_a_use_site() {
    for (tag, guard, other) in [
        ("self", "Codec", ""),
        ("indirect", "Format", "resolve instance Format a\n  | codec: Codec a => format _ = 1"),
        ("ordinary", "Format", "instance ViaCodec a: (Codec a) => Format a\n  format _ = 1"),
    ] {
        let source = format!(r#"
signature Codec a
  encode: a -> Int
signature Format a
  format: a -> Int

resolve instance Codec a
  | preferred: {guard} a => encode _ = 1
  | fallback: a ~ Int => encode _ = 2

{other}

main: Int
main = 0
"#);
        let dir = common::project(tag, &[("Main.cinch", &source)]);
        let err = common::build(&dir, "Main.cinch", "prog").expect_err("negative dependency cycle");
        assert!(err.contains("unstratified resolve instance"), "{tag}: {err}");
    }
}

#[test]
fn resolution_lint_observes_only_the_winning_clause() {
    let source = r#"
import meta/compiler (diag)

signature Codec a
  tag: a -> Int

resolve instance Codec a
  | losing: a ~ Int => tag _ = 9
  | winning (before losing): a ~ Int => tag _ = 4

meta lint prohibit-codec = do
  f <- meta/functions { name = "main" }
  chosen <- meta/resolved-instances { clause = "winning" }
  guard (chosen.caller == f.symbol)
  insert compiler/Diagnostic (diag/error "E-CODEC" f.span "prohibited codec selected")

main: Int
main = tag (1: Int)
"#;
    let dir = common::project("resolve-audit", &[("Main.cinch", source)]);
    let err = common::build(&dir, "Main.cinch", "prog").expect_err("lint must see the ranked winner");
    assert!(err.contains("prohibited codec selected"), "{err}");
    let allowed = source.replace("clause = \"winning\"", "clause = \"losing\"");
    assert_eq!(run_program("resolve-audit-loser", &allowed), 4);
}

#[test]
fn resolve_payload_codecs_across_modules() {
    let policy = r#"
export PayloadCodec, encoding, Protobuf, proto, MsgPack, pack, Json, json, DefaultPolicy

signature Protobuf a
  proto: a -> Int
signature MsgPack a
  pack: a -> Int
signature Json a
  json: a -> Int
signature PayloadCodec policy a
  encoding: a -> Int
data DefaultPolicy
  | Default: DefaultPolicy

resolve instance PayloadCodec DefaultPolicy a
  | unit: a ~ Unit => encoding _ = 1
  | bytes: a ~ Bytes => encoding _ = 2
  | protobuf: Protobuf a => encoding x = proto x
  | msgpack: MsgPack a => encoding x = pack x
  | json: Json a => encoding x = json x
"#;
    let app = r#"
import codecs (PayloadCodec, encoding, Protobuf, proto, MsgPack, pack, Json, json, DefaultPolicy)
import data/bytes (bytes-from-list)

data Event
  | Sent: Event
data Message
  | Received: Message
data Log
  | Logged: Log

instance Protobuf_Event: Protobuf Event
  proto _ = 3
instance MsgPack_Event: MsgPack Event
  pack _ = 9
instance MsgPack_Message: MsgPack Message
  pack _ = 4
instance Json_Message: Json Message
  json _ = 9
instance Json_Log: Json Log
  json _ = 5

run: (PayloadCodec DefaultPolicy a) => a -> Int
run x = encoding x

main: Int
main = run () + run (bytes-from-list [1]) * 2 + run Sent * 4 + run Received * 8 + run Logged * 16
"#;
    let dir = common::project("resolve-codecs", &[("codecs.cinch", policy), ("Main.cinch", app)]);
    assert_eq!(run_project(&dir), 129);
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

resolve instance Codec App b extending (Codec Base b)
  | special (before int): b ~ Int => tag _ = 9

data Leaf
  | MkLeaf: Leaf

resolve instance Codec Leaf c extending (Codec App c)
  | leaf (after unit, before special): c ~ Int => tag _ = 8

use-base: (Codec Base a) => a -> Int
use-base x = tag x

use-app: (Codec App a) => a -> Int
use-app x = tag x

use-leaf: (Codec Leaf a) => a -> Int
use-leaf x = tag x

main: Int
main = use-base (1: Int) * 10 + use-app (1: Int) + use-app () * 20 + use-leaf () + use-leaf (1: Int)
"#;
    assert_eq!(run_program("resolve-extending", source), 151);
}

#[test]
fn resolve_uses_first_ready_clause_not_smallest_depth() {
    let source = r#"
signature C policy a
  tag: a -> Int

data P
  | MkP: P

resolve instance C P a
  | first (after unit): a ~ Int => tag _ = 1
  | unit: a ~ Unit => tag _ = 2
  | last: a ~ Int => tag _ = 3

main: Int
main = tag (3: Int)
"#;
    assert_eq!(run_program("resolve-first-ready", source), 1);
}

#[test]
fn resolve_compares_all_rank_digits() {
    let mut source = String::from("signature C a\n  tag: a -> Int\n\nresolve instance C a\n");
    for i in 0..10 {
        source.push_str(&format!("  | skip{i}: a ~ Unit => tag _ = 0\n"));
    }
    source.push_str("  | later (after earlier): a ~ Int => tag _ = 1\n  | earlier: a ~ Int => tag _ = 2\n\nmain: Int\nmain = tag (3: Int)\n");
    assert_eq!(run_program("resolve-multi-digit", &source), 2);
}

#[test]
fn resolve_rejects_invalid_inheritance_and_order_references() {
    for (tag, ladder, expected) in [
        ("missing-parent", "C P a extending (C Q a)\n  | x: a ~ Int => tag _ = 1", "unknown resolve instance parent"),
        ("missing-label", "C P a\n  | x (after y): a ~ Int => tag _ = 1", "unknown resolve clause `y`"),
        ("duplicate-label", "C P a\n  | x: a ~ Int => tag _ = 1\nresolve instance C Q a extending (C P a)\n  | x: a ~ Unit => tag _ = 2", "duplicate resolve clause `x`"),
    ] {
        let source = format!(r#"
signature C policy a
  tag: a -> Int
data P
  | MkP: P
data Q
  | MkQ: Q

resolve instance {ladder}

main: Int
main = 0
"#);
        let dir = common::project(tag, &[("Main.cinch", &source)]);
        let err = common::build(&dir, "Main.cinch", "prog").expect_err("invalid resolve ladder");
        assert!(err.contains(expected), "{tag}: {err}");
    }
}

#[test]
fn resolve_does_not_commit_a_polymorphic_fallback() {
    for (tag, earlier) in [
        ("prefix-equality", "resolve instance Codec a\n  | int: a ~ Int => tag _ = 9"),
        ("prefix-direct", "instance DirectInt: Codec Int\n  tag _ = 9\nresolve instance Codec a"),
    ] {
        let source = format!(r#"
signature Mark a
  mark: a -> Int

signature Codec a
  tag: a -> Int

{earlier}
  | fallback: Mark a => tag _ = 1

fragile: forall a. (Mark a) => a -> Int
fragile x = tag x

main: Int
main = 0
"#);
        let dir = common::project(tag, &[("Main.cinch", &source)]);
        let err = common::build(&dir, "Main.cinch", "prog").expect_err("a caller may choose Int");
        assert!(err.contains("prefix is not apart"), "{tag}: {err}");
    }
}

#[test]
fn resolve_defers_to_the_callers_dictionary_and_accepts_disjoint_heads() {
    let source = r#"
signature Mark a
  mark: a -> Int

instance MarkUnit: Mark Unit
  mark _ = 4

signature Codec a
  tag: a -> Int

resolve instance Codec a
  | int: a ~ Int => tag _ = 9
  | fallback: Mark a => tag x = mark x

via-codec: forall a. (Codec a) => a -> Int
via-codec x = tag x

via-list: forall a. (Mark (List a)) => List a -> Int
via-list xs = tag xs

main: Int
main = via-codec (1: Int) * 10 + via-codec ()
"#;
    assert_eq!(run_program("resolve-apart", source), 94);
}

#[test]
fn resolve_implicit_guards_ignore_named_evidence_unless_wired() {
    let source = r#"
signature Mark a
  mark: a -> Int

named instance OptIn: Mark Int
  mark _ = 6

signature Codec a
  tag: a -> Int

named resolve instance Alternate: Codec a
  | preferred: a ~ Int => tag _ = 7
  | unit: a ~ Unit => tag _ = 3

resolve instance Codec a
  | guarded: Mark a => tag x = mark x
  | ordinary: a ~ Int => tag _ = 2

wired: Int -> Int
wired x = with (choice = OptIn) in tag x

main: Int
main = tag (1: Int) * 10 + wired 1
"#;
    assert_eq!(run_program("resolve-named-guard", source), 26);
    let selected = source.replace("tag (1: Int) * 10 + wired 1",
        "with (choice = Alternate) in tag (1: Int) * 10 + tag ()");
    assert_eq!(run_program("resolve-selected-ladder", &selected), 73);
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
