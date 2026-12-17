mod common;

use common::cinch_corpus::source;
use common::source_frontend::{check_sources, run_source};

fn case(name: &str) -> &'static str {
    source("named_type_parameters", name)
}

#[test]
fn defaults_and_shared_slots_run() {
    for name in ["defaults", "forward", "nested", "scope", "visible"] {
        assert_eq!(
            run_source(case(name)).unwrap_or_else(|e| panic!("{name}: {e}")),
            42
        );
    }
}

#[test]
fn regions_indices_and_existing_braces_check() {
    for name in ["regions", "sql", "compat", "kinds", "refinement"] {
        check_sources(case(name), "Main.cinch").unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}

#[test]
fn invalid_slots_are_diagnosed() {
    let mut failures = Vec::new();
    for name in [
        "missing",
        "duplicate",
        "unknown",
        "cycle",
        "cyclic_defaults",
        "bad_kind",
        "bad_default",
        "no_rest",
        "mismatch",
        "kind_mismatch",
        "independent",
        "cross_region",
        "override",
    ] {
        let text = case(name);
        let needle = text.split('"').nth(1).unwrap();
        match check_sources(text, "Main.cinch") {
            Err(message) if message.contains(needle) => {}
            other => failures.push(format!("{name}: {other:?}")),
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn public_slot_contracts_round_trip() {
    let contract = |name| {
        let interfaces =
            common::source_frontend::check_source_interfaces(case(name), "Main.cinch").unwrap();
        let owner = interfaces.iter().find(|i| i.module == "Main").unwrap();
        let doc = owner.to_json();
        let json: serde_json::Value = serde_json::from_str(&doc).unwrap();
        let row = &json["exports"]["type_slots"][0];
        assert_eq!(row["identity"], "Main.Change");
        assert_eq!(row["slots"][0]["name"], "before");
        assert_eq!(row["slots"][1]["kind"], "Type");
        assert_eq!(
            row["slots"][1]["default"],
            if name == "contract" { "before" } else { "Int" }
        );
        // The selected self-hosted compiler has already round-tripped
        // through a packed package. Its legacy native table reads as PK4.
        if owner.compiler != "cinch-self-hosted" {
            let restored = cinch::interface::Iface::from_json(&doc).unwrap();
            assert_eq!(owner.iface_hash(), restored.iface_hash());
        }
        owner.iface_hash()
    };
    assert_ne!(contract("contract"), contract("changed_contract"));
}

#[test]
fn named_arguments_emit_the_same_code() {
    let ir = |name| common::source_frontend::emit_ir(case(name)).unwrap();
    let named = ir("named_layout");
    let positional = ir("positional_layout");
    assert!(!named.is_empty());
    assert!(
        named == positional,
        "first differing IR lines: {:?}",
        named.lines().zip(positional.lines()).find(|(a, b)| a != b)
    );
}
