#[path = "common/mod.rs"]
mod common;

use common::cinch_corpus::source;
use std::process::Command;

fn project(case: &str) -> std::path::PathBuf {
    common::project(
        case,
        &[
            ("tags.cinch", source("syntax_islands", "tags")),
            ("Main.cinch", source("syntax_islands", case)),
        ],
    )
}

#[test]
fn selective_import_expands_nested_host_and_preserves_layout() {
    let dir = project("selective");
    let exe = common::build_executable(&dir, "Main.cinch", "nested").unwrap();
    let output = Command::new(exe)
        .env("CINCH_LEAK_CHECK", "1")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(42), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("leaked=0"));
    common::cleanup(&dir);
}

#[test]
fn reject_invalid_syntax_before_ordinary_elaboration() {
    for (case, expected) in [
        ("duplicate", "duplicate syntax alias"),
        ("missing", "nonexistent"),
        ("forbidden", "no-macros"),
        ("mismatch", "does not match"),
    ] {
        let dir = project(case);
        let message = common::check(&dir, "Main.cinch").expect_err(case);
        assert!(message.contains(expected), "{case}: {message}");
        common::cleanup(&dir);
    }
}

#[test]
fn isolated_seed_has_the_same_entity_table_as_the_standalone_expander() {
    assert_eq!(
        include_bytes!("../src/html-entities.json").as_slice(),
        include_bytes!("../../tools/cinch-malleable/src/html-entities.json").as_slice(),
    );
}

#[test]
fn bundle_resolves_syntax_declared_in_a_later_section_without_disk_sources() {
    let bundle = format!(
        "-- source: Main.cinch\n{}\n-- source: src/widgets.cinch\n{}",
        source("syntax_islands", "selective").replace("syntax tags", "syntax widgets"),
        source("syntax_islands", "tags"),
    );
    cinch::driver::scan_file(&bundle, "bundle.cinch").unwrap();
}
