//! A frame may be released only after all callees have finished with it.
mod common;

use common::cinch_corpus::source;
use std::process::Command;

fn run(case: &str, publish: bool, renamed: bool, rebuild: bool) {
    let code = |name| {
        let src = source("escape_summary", name);
        if renamed {
            src.replace("select", "pick")
                .replace("relay ", "pass-on ")
                .replace("relay:", "pass-on:")
                .replace("export relay", "export pass-on")
                .replace("add ", "offset ")
                .replace("add:", "offset:")
                .replace("decide", "choose-step")
        } else {
            src.to_string()
        }
    };
    let mut entry = code(case);
    let capture = case.ends_with("capture");
    if publish {
        entry = entry
            .replace("98", "99")
            .replace("1960", if capture { "2070" } else { "2069" })
            .replace("1957", if capture { "2067" } else { "2066" });
    }
    let dir = common::project(
        "escape_summary",
        &[
            ("Main.cinch", &entry),
            ("fixture/helper.cinch", &code("helper")),
            ("fixture/relay.cinch", &code("relay")),
        ],
    );
    let exe = dir.join("program");
    let profile = cinch::core::TargetProfile::native();
    let staged = common::external_frontend::configured().unwrap().is_some();
    let versions: &[&str] = if rebuild {
        &["helper", "retain", "helper"]
    } else {
        &["helper"]
    };
    for &version in versions {
        std::fs::write(dir.join("fixture/helper.cinch"), code(version)).unwrap();
        assert_eq!(
            common::build_executable_with_profile(&dir, "Main.cinch", &exe, &profile).unwrap(),
            0
        );
        let out = Command::new(&exe)
            .env("CINCH_LEAK_CHECK", "1")
            .env("CINCH_RC_DEBUG", "1")
            .env("CINCH_ALLOC_STATS", "1")
            .output()
            .unwrap();
        let log = String::from_utf8_lossy(&out.stderr);
        let retains = version == "retain";
        eprintln!("{case} publish={publish} renamed={renamed} {version}: {log}");
        assert_eq!(out.status.code(), Some(i32::from(retains)), "{log}");
        assert!(log.contains("leaked=0"), "{log}");
        if staged || capture {
            let count: usize = log
                .split_once("header-blocks=")
                .unwrap()
                .1
                .split_whitespace()
                .next()
                .unwrap()
                .parse()
                .unwrap();
            // The seed can return a tag and payload directly. With an
            // open set of possible results it also needs the wrapper.
            let saved = if capture && (staged || retains) { 2 } else { 1 };
            let ordinary = if retains { 98 } else { 0 };
            assert_eq!(count, ordinary + usize::from(publish) * saved, "{log}");
        }
        if staged {
            let ir = std::fs::read_to_string(exe.with_extension("ll")).unwrap();
            let frames: Vec<_> = ir
                .lines()
                .filter(|line| line.contains("%fslot") && line.contains(" = alloca "))
                .collect();
            assert_eq!(frames.len(), usize::from(!retains), "{frames:?}");
            if let Some(frame) = frames.first() {
                assert!(frame.contains("[5 x i64]"), "{frame}");
            }
        }
    }
    common::cleanup(&dir);
}

#[test]
fn split_and_invalidate() {
    run("rare", false, false, true);
    run("rare", true, true, true);
}

#[test]
fn explicit_storage() {
    run("client", false, false, false);
    run("explicit", false, false, false);
    run("explicit", true, false, false);
}

#[test]
fn effect_order_and_lifetime() {
    let files =
        common::cinch_corpus::project_files("escape_summary", source("escape_summary", "trace"));
    let (exit, output, _) = common::source_frontend::run_project_ir_at_scope(&files, true).unwrap();
    assert_eq!((exit, output.as_str()), (0, "abcabd"));
}

#[test]
fn separate_publication_edges() {
    run("explicit-edges", false, false, false);
    run("explicit-edges", true, false, false);
    run("edges", false, false, true);
    run("edges", true, true, true);
}

#[test]
fn local_alias_destinations() {
    let files =
        common::cinch_corpus::project_files("escape_summary", source("escape_summary", "local"));
    let (exit, _, ir) = common::source_frontend::run_project_ir_at_scope(&files, true).unwrap();
    assert_eq!(exit, 0);
    if common::external_frontend::configured().unwrap().is_some() {
        let direct = ir
            .split("\ndefine ")
            .find(|b| b.lines().next().unwrap_or("").contains(".direct"))
            .expect("direct definition")
            .split_once("\n}")
            .unwrap()
            .0;
        assert!(!direct.contains("@__apply"), "{direct}");
        assert!(
            !direct.contains("alloc.closure") && !direct.contains("cinch_alloc_shaped"),
            "{direct}"
        );
    }
}

#[test]
fn case_and_intervening_let_sink_partial_escape() {
    let dir = common::project(
        "escape_summary_case_sink",
        &[("Main.cinch", source("escape_summary", "case_sink"))],
    );
    let exe = dir.join("program");
    let profile = cinch::core::TargetProfile::native();
    assert_eq!(
        common::build_executable_with_profile(&dir, "Main.cinch", &exe, &profile).unwrap(),
        0
    );
    let out = Command::new(&exe)
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_RC_DEBUG", "1")
        .env("CINCH_ALLOC_STATS", "1")
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success() && log.contains("leaked=0"), "{log}");
    if common::external_frontend::configured().unwrap().is_some() {
        let ir = std::fs::read_to_string(exe.with_extension("ll")).unwrap();
        let sink_ctor = ir
            .split("\ndefine ")
            .find(|b| b.lines().next().unwrap_or("").contains("sink$2dctor$2dcase"))
            .expect("sink-ctor-case")
            .split_once("\n}")
            .unwrap()
            .0;
        assert!(
            !sink_ctor.contains("alloc.ctor") && !sink_ctor.contains("cinch_alloc_shaped"),
            "sunk constructor scrutinized in all using arms must not heap-allocate:\n{sink_ctor}"
        );
    }
    common::cleanup(&dir);
}

#[test]
fn returned_capture() {
    for publish in [false, true] {
        run("explicit-capture", publish, false, false);
        run("capture", publish, true, true);
    }
}

#[test]
fn independent_work_before_publication() {
    for publish in [false, true] {
        run("explicit-delayed-capture", publish, false, false);
        run("delayed-capture", publish, true, true);
    }
}

#[test]
fn callback_after_resumption() {
    let files = common::cinch_corpus::project_files(
        "escape_summary",
        source("escape_summary", "resume-tail"),
    );
    let (exit, _, _) = common::source_frontend::run_project_ir_at_scope(&files, true).unwrap();
    assert_eq!(exit, 0);
}
