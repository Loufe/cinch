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

#[test]
fn surface() {
    run("surface");
}

#[test]
fn documentation_keeps_written_types() {
    use cinch::cinchdoc::{parse_source, render_module};
    let text = source("shape_syntax", "surface");
    let interfaces = common::source_frontend::check_source_interfaces(text, "Main.cinch").unwrap();
    let owner = interfaces.iter().find(|i| i.module == "Main").unwrap();
    let json = serde_json::from_str(&owner.to_json()).unwrap();
    for contract in [None, Some(&json)] {
        let docs = parse_source(text, Some("Main"), "Main.cinch", contract, false).unwrap();
        let rendered = render_module(&docs, true);
        for expected in [
            "error = String",
            "Engine { ..e }",
            "shape Options = { port: Int }",
            "effects App = [IO, STM]",
            "Options -> Int",
            "{ port: Int } -> App Int",
            "forall b {..}",
        ] {
            assert!(rendered.contains(expected), "{expected}: {rendered}");
        }
        assert!(
            !rendered.contains("View$") && !rendered.contains("source$"),
            "{rendered}"
        );
        assert!(docs.orphans.is_empty(), "{:?}", docs.orphans);
    }
}

#[test]
fn checked_documentation_recovers_slot_labels() {
    use cinch::cinchdoc::{parse_source, render_module};
    let text = source("named_type_parameters", "positional_layout");
    let interfaces = common::source_frontend::check_source_interfaces(text, "Main.cinch").unwrap();
    let owner = interfaces.iter().find(|i| i.module == "Main").unwrap();
    let json = serde_json::from_str(&owner.to_json()).unwrap();
    let docs = parse_source(text, Some("Main"), "Main.cinch", Some(&json), false).unwrap();
    let rendered = render_module(&docs, true);
    assert!(
        rendered.contains("left = Int") && rendered.contains("right = Int"),
        "{rendered}"
    );
}

#[test]
fn manual_examples_match_the_shared_corpus() {
    let reference = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../reference");
    for (file, cases) in [
        (
            "03-expressions-and-patterns.md",
            &[
                "sections",
                "records",
                "sequencing",
                "named",
                "partial",
                "width",
                "open",
            ][..],
        ),
        ("04-types-and-kinds.md", &["slots", "forall"]),
        ("09-effects-and-capabilities.md", &["effects"]),
        ("27-language-server.md", &["surface"]),
    ] {
        let manual = std::fs::read_to_string(reference.join(file)).unwrap();
        for case in cases {
            let (_, program) = source("shape_syntax", case).split_once('\n').unwrap();
            assert!(
                manual.split("```cinch\n").skip(1).any(|block| block
                    .split("```")
                    .next()
                    .unwrap()
                    .trim()
                    == program.trim()),
                "{file}: {case}"
            );
        }
    }
}
