mod common;

use common::cinch_corpus::source;
use common::source_frontend::{check_sources, run_source};

fn run(name: &str) {
    let text = source("shape_syntax", name);
    assert_eq!(
        run_source(text).unwrap_or_else(|e| panic!("{name}: {e}")),
        42
    );
}

fn refuse(name: &str) {
    let text = source("shape_syntax", name);
    let needle = text.split('"').nth(1).unwrap();
    match check_sources(text, "Main.cinch") {
        Err(message) if message.contains(needle) => {}
        other => panic!("{name}: {other:?}"),
    }
}

#[test]
fn projections() {
    run("slots");
    refuse("bad_projection");
}

#[test]
fn infer_remainder() {
    run("forall");
}

#[test]
fn records() {
    run("records");
}

#[test]
fn sections() {
    run("sections");
}

#[test]
fn sequencing() {
    run("sequencing");
}

#[test]
fn named() {
    run("named");
}

#[test]
fn width() {
    run("width");
}

#[test]
fn inline() {
    run("inline");
}

#[test]
fn open() {
    run("open");
}

#[test]
fn effects() {
    run("effects");
}

#[test]
fn reject_slot_message() {
    refuse("slot_message");
}

#[test]
fn reject_cycle() {
    refuse("cycle");
}

#[test]
fn reject_duplicate() {
    refuse("duplicate");
}

#[test]
fn reject_effect_cycle() {
    refuse("effect_cycle");
}

#[test]
fn reject_wrong() {
    refuse("wrong");
}

#[test]
fn reject_missing() {
    refuse("missing");
}

#[test]
fn reject_typo() {
    refuse("typo");
}

#[test]
fn reject_nominal() {
    refuse("nominal");
}

#[test]
fn reject_strict() {
    refuse("strict");
}

#[test]
fn reject_no_exit() {
    refuse("no_exit");
}

#[test]
fn modules() {
    run("modules");
}
#[test]
fn partial() {
    run("partial");
}
#[test]
fn reject_extra() {
    refuse("extra");
}
#[test]
fn nested() {
    run("nested");
}

#[test]
fn reject_duplicate_name() {
    refuse("duplicate_name");
}

#[test]
fn reject_duplicate_effect() {
    refuse("duplicate_effect");
}

#[test]
fn reject_open_alias() {
    refuse("open_alias");
}

#[test]
fn reject_row_change() {
    refuse("row_change");
}

#[test]
fn reject_abstract() {
    refuse("abstract");
}
