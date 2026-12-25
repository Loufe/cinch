//! A source origin marker must not turn a layout wrapper into a declaration.
mod common;

use common::{cinch_corpus::source, source_frontend::check_sources};

#[test]
fn explicit_and_implicit_entries_have_one_module_each() {
    for case in ["explicit", "implicit"] {
        check_sources(&source("source_sections", case), "Main.cinch")
            .unwrap_or_else(|err| panic!("{case}: {err}"));
    }
    let diagnostic = check_sources(&source("source_sections", "duplicate"), "Main.cinch")
        .expect_err("two actual Main declarations must conflict");
    assert!(diagnostic.to_lowercase().contains("duplicate module"), "{diagnostic}");
}
