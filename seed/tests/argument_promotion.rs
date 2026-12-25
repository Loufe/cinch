//! CT-206. Promote demanded words of immutable products at direct calls.
//! The seed participates in runtime checks. Only the selected stage exposes
//! the native worker ABI and the separately compiled provider boundary.
mod common;
#[path = "common/separate_provider.rs"]
mod separate_provider;

use common::cinch_corpus::source;
use std::{fs, path::Path, process::Command};

fn rename(text: &str, renamed: bool) -> String {
    if !renamed {
        return text.to_owned();
    }
    text.replace("Packet", "Parcel")
        .replace("Tile", "Block")
        .replace("score", "rating")
        .replace("cost", "price")
        .replace("bridge", "relay")
        .replace("barrier", "boundary")
        .replace("consume", "applyopaque")
        .replace("guarded", "gated")
        .replace("optional", "maybevalue")
        .replace("through", "invoke")
        .replace("local", "route")
        .replace("remote", "foreignvalue")
        .replace("update", "change")
        .replace("produce", "manufacture")
}

fn worker<'a>(ir: &'a str, name: &str) -> &'a str {
    let prefix = format!("@\"cinch.typed.m.Main.{name}");
    ir.split("\ndefine ")
        .skip(1)
        .find(|body| {
            let header = body.lines().next().unwrap();
            header.contains(&prefix) && !header.contains(".app\"(")
        })
        .unwrap_or_else(|| panic!("missing {prefix}"))
        .split_once("\n}")
        .unwrap()
        .0
}

fn check_ir(ir: &str, renamed: bool) {
    let body = |name: &str| worker(ir, &rename(name, renamed));
    let barrier = body("barrier");
    let (entry, arms) = barrier.split_once("br i1").expect(barrier);
    assert!(!entry.contains("load i64"), "premature projection in {barrier}");
    for (wrapper, callee, slots) in [("bridge", "score", [0, 3]), ("local", "cost", [1, 2])] {
        let projected = format!("{}#ww", rename(callee, renamed));
        let promoted = format!("{}#ww", rename(wrapper, renamed));
        for name in [&projected, &promoted] {
            let scalar = worker(ir, name);
            let header = scalar.lines().next().unwrap();
            assert!(header.starts_with("private "), "{header}");
            assert!(header.contains("(i64 %arg0, i64 %arg1)"), "{header}");
            assert!(!scalar.contains("load ") && !scalar.contains("inttoptr"), "{scalar}");
        }
        let forward = worker(ir, &promoted);
        assert!(forward.contains(&format!(".{projected}\"(i64 %arg0, i64 %arg1)")), "{forward}");

        // Only the chosen arm may unpack a live box. Check the actual call
        // edge and slot identities independently from the worker signatures.
        let call = format!(".{promoted}\"(");
        let loads = arms.split(":\n")
            .find_map(|block| block.split_once(&call).map(|(before, _)| before))
            .unwrap_or_else(|| panic!("expected {promoted} in {barrier}"));
        assert_eq!(loads.matches("load i64").count(), 2, "{barrier}");
        for slot in slots.into_iter().filter(|slot| *slot != 0) {
            assert!(loads.lines().any(|line| {
                line.contains("getelementptr") && line.ends_with(&format!(", i64 {slot}"))
            }), "missing slot {slot} in {barrier}");
        }
    }

    // The second call builds a fresh six-word packet. Its observable
    // arguments must still execute even when the box itself disappears.
    let direct = format!(".{}#ww\"(", rename("score", renamed));
    let calls = ir.lines().filter(|line| line.contains("call ") && line.contains(&direct));
    assert_eq!(calls.count(), 2, "expected projected and constructor calls");
    assert!(!ir.contains("call ptr @cinch.typed.alloc.ctor(i64 48,"));

    // The branch must still dominate the first payload load. A nullary
    // constructor can have a tag in its header but no readable fields.
    for name in ["guarded", "optional"] {
        let guarded = body(name);
        let (entry, arms) = guarded.split_once("br i1").expect(guarded);
        let tag_loads = usize::from(name == "optional");
        assert!(entry.matches("load i64").count() <= tag_loads, "{entry}");
        assert!(arms.matches("load i64").count() >= 2, "{arms}");
    }
    // Both selected fields are used, yet the complete record also escapes.
    let escape = body("consume");
    assert!(escape.contains("@__apply"), "{escape}");
    let update = body("update$21");
    let (before, after) = update.split_once("store i64").expect(update);
    assert!(before.contains("ptr %arg0") && before.contains("load i64"), "{before}");
    assert!(after.contains("load i64"), "{after}");
}

fn build_and_run(dir: &Path, renamed: bool, expected: &[u8]) {
    separate_provider::build(dir, "fixture/provider.cinch");
    let exe = dir.join("program");
    let output = Command::new(&exe)
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_RC_DEBUG", "1")
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success() && log.contains("leaked=0"), "{log}");
    assert_eq!(output.stdout, expected);
    if common::external_frontend::configured().unwrap().is_some() {
        check_ir(&fs::read_to_string(exe.with_extension("ll")).unwrap(), renamed);
    }
}

#[test]
fn demanded_fields_preserve_writes_guards_and_unknown_consumers() {
    let provider = source("argument_promotion", "provider");
    let alternate = source("argument_promotion", "alternate").trim();
    let remote = provider
        .lines()
        .find(|line| line.starts_with("remote") && line.contains('='))
        .unwrap();
    let edited = provider.replace(remote, alternate);
    for renamed in [false, true] {
        let client = rename(source("argument_promotion", "client"), renamed);
        let original = rename(provider, renamed);
        let dir = common::project(
            "argument_promotion",
            &[("Main.cinch", &client), ("fixture/provider.cinch", &original)],
        );
        // First print the otherwise discarded argument, then the callback
        // result plus the two local fields. Reuse paths and client verbatim
        // when the opaque callback switches from fields 1/5 to fields 2/4.
        build_and_run(&dir, renamed, b"23115");
        fs::write(dir.join("fixture/provider.cinch"), rename(&edited, renamed)).unwrap();
        build_and_run(&dir, renamed, b"23105");
        common::cleanup(&dir);
    }
}
