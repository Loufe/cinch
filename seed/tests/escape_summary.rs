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
                .replace("add", "offset")
                .replace("decide", "choose-step")
        } else {
            src.to_string()
        }
    };
    let mut entry = code(case);
    if publish {
        entry = entry
            .replace("98", "99")
            .replace("1960", "2069")
            .replace("1957", "2066");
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
        if staged {
            let count: usize = log
                .split_once("header-blocks=")
                .unwrap()
                .1
                .split_whitespace()
                .next()
                .unwrap()
                .parse()
                .unwrap();
            let ir = std::fs::read_to_string(exe.with_extension("ll")).unwrap();
            assert_eq!(
                count,
                usize::from(publish) + if retains { 98 } else { 0 },
                "{log}"
            );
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
