//! The viral reading of `#[diverges]`, asked for with
//! `deny(undeclared-diverges)`: where it is in force, a definition that
//! reaches a `#[diverges]` one must carry the marker itself. Everywhere
//! else the marker stays non-viral and the transitive fact is only recorded.
//!
//! The programs run through the selected frontend, so the same file pins the
//! Rust seed and a staged compiler.

mod common;

use common::source_frontend::{check_source_interfaces, check_sources};

const UNMARKED: &str = "is not marked `#[diverges]`";

const SPIN: &str = "#[diverges]\n\
                    spin: Nat -> Nat\n\
                    spin n = spin n\n\
                    \n";

const MAIN: &str = "\nmain: Int\nmain = 0\n";

fn accepts(name: &str, body: &str) {
    let src = format!("{SPIN}{body}{MAIN}");
    if let Err(error) = check_sources(&src, name) {
        panic!("{name}: expected the module to check: {error}");
    }
}

fn rejects(name: &str, body: &str) {
    let src = format!("{SPIN}{body}{MAIN}");
    match check_sources(&src, name) {
        Ok(()) => panic!("{name}: expected an error containing {UNMARKED:?}"),
        Err(error) => assert!(
            error.contains(UNMARKED),
            "{name}: error {error:?} does not contain {UNMARKED:?}"
        ),
    }
}

#[test]
fn a_caller_is_not_asked_for_the_marker_by_default() {
    accepts("viral-default", "twice: Nat -> Nat\ntwice n = spin (spin n)\n");
}

#[test]
fn a_denied_caller_must_carry_the_marker() {
    rejects(
        "viral-denied",
        "#[deny(undeclared-diverges)]\ntwice: Nat -> Nat\ntwice n = spin (spin n)\n",
    );
}

#[test]
fn a_denied_caller_that_carries_the_marker_is_accepted() {
    accepts(
        "viral-marked",
        "#[deny(undeclared-diverges)]\n#[diverges]\ntwice: Nat -> Nat\ntwice n = spin (spin n)\n",
    );
}

#[test]
fn the_marker_is_owed_through_an_unmarked_caller() {
    // `outer` never names `spin`; it reaches it through `twice`.
    rejects(
        "viral-transitive",
        "twice: Nat -> Nat\n\
         twice n = spin (spin n)\n\
         \n\
         #[deny(undeclared-diverges)]\n\
         outer: Nat -> Nat\n\
         outer n = twice n + 1\n",
    );
}

#[test]
fn a_denied_definition_that_reaches_no_divergence_owes_nothing() {
    accepts(
        "viral-total",
        "#[deny(undeclared-diverges)]\nsucc: Nat -> Nat\nsucc n = n + 1\n",
    );
}

#[test]
fn a_module_can_ask_for_the_marker_everywhere() {
    let src = format!(
        "#![deny(undeclared-diverges)]\n\n{SPIN}twice: Nat -> Nat\ntwice n = spin (spin n)\n{MAIN}"
    );
    match check_sources(&src, "viral-module") {
        Ok(()) => panic!("viral-module: expected an error containing {UNMARKED:?}"),
        Err(error) => assert!(error.contains(UNMARKED), "viral-module: unexpected error {error:?}"),
    }
}

#[test]
fn an_interface_records_what_may_diverge() {
    // An importer sees no bodies, so the marker and what reaches it travel
    // in the interface; a total definition records nothing.
    let src = format!(
        "{SPIN}twice: Nat -> Nat\ntwice n = spin (spin n)\n\nplain: Nat -> Nat\nplain n = n + 1\n{MAIN}"
    );
    let interfaces = check_source_interfaces(&src, "Main.cinch").expect("interfaces");
    let main = interfaces.iter().find(|i| i.module == "Main").expect("Main interface");
    let diverges = |name: &str| {
        main.assertions
            .iter()
            .any(|a| a.name == name && a.facts.iter().any(|f| f.starts_with("diverges")))
    };
    assert!(diverges("spin"), "the marked definition records it: {:?}", main.assertions);
    assert!(diverges("twice"), "its caller records it: {:?}", main.assertions);
    assert!(!diverges("plain"), "a total definition records nothing: {:?}", main.assertions);
}

#[test]
fn a_denied_caller_answers_for_an_imported_definition() {
    // `unfold` is marked in the base library, and a staged compiler sees
    // only its interface, which records that it may diverge.
    let src = "import data/list (unfold)\n\
               \n\
               #[deny(undeclared-diverges)]\n\
               count-up: Nat -> List Nat\n\
               count-up n = unfold (\\k -> if k < n then Some (k, k + 1) else None) 0\n\
               \n\
               main: Int\n\
               main = 0\n";
    match check_sources(src, "viral-imported") {
        Ok(()) => panic!("viral-imported: expected an error containing {UNMARKED:?}"),
        Err(error) => assert!(error.contains(UNMARKED), "viral-imported: {error:?}"),
    }
}

/// The marker is owed whether or not the loop can be cancelled: a
/// cancellation checkpoint bounds how long a caller waits, not whether the
/// loop ends on its own.
#[test]
fn a_cancellable_loop_owes_the_marker_too() {
    let wait = "#[diverges]\n\
                spin-cancel: Runtime r => Nat -> [Cancel r] Int\n\
                spin-cancel n = if pollCancel () then 0 else spin-cancel n\n\
                \n";
    rejects(
        "viral-cancellable",
        &format!(
            "{wait}#[deny(undeclared-diverges)]\n\
             wait: Runtime r => Nat -> [Cancel r] Int\n\
             wait n = spin-cancel n\n"
        ),
    );
    accepts(
        "viral-cancellable-marked",
        &format!(
            "{wait}#[deny(undeclared-diverges)]\n#[diverges]\n\
             wait: Runtime r => Nat -> [Cancel r] Int\n\
             wait n = spin-cancel n\n"
        ),
    );
}
