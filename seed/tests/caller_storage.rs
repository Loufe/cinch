//! Exercise caller-owned scratch while older activations still need it.
mod common;

use common::cinch_corpus::{project_files, source};
use std::process::Command;

fn recursive(case: &str, save: bool, retains: bool) {
    let code = |name| {
        let src = source("caller_storage", name);
        if save {
            src.replace("visit ", "inspect ")
                .replace("visit:", "inspect:")
                .replace("export visit", "export inspect")
                .replace("decide", "pick")
                .replace("add", "offset")
                .replace("32 False", "32 True")
                .replace("== 20", "== 12")
        } else {
            src.to_owned()
        }
    };
    let dir = common::project(
        "caller_storage",
        &[
            ("Main.cinch", &code(case)),
            (
                "fixture/visitor.cinch",
                &code(if retains { "retain" } else { "visitor" }),
            ),
        ],
    );
    let exe = dir.join("program");
    let profile = cinch::core::TargetProfile::native();
    assert_eq!(
        common::build_executable_with_profile(&dir, "Main.cinch", &exe, &profile).unwrap(),
        0
    );
    let result = Command::new(&exe)
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_RC_DEBUG", "1")
        .env("CINCH_ALLOC_STATS", "1")
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&result.stderr);
    eprintln!("{case} save={save} retains={retains} {log}");
    assert_eq!(result.status.code(), Some(i32::from(retains)), "{log}");
    assert!(log.contains("leaked=0"), "{log}");
    if common::external_frontend::configured().unwrap().is_some() {
        // A combined project can specialize away even the published closure.
        // tooling/check-caller-storage.py checks the exact packed ABI costs.
        let blocks: usize = log
            .split_once("header-blocks=")
            .unwrap()
            .1
            .split_whitespace()
            .next()
            .unwrap()
            .parse()
            .unwrap();
        assert!(
            blocks <= if retains { 32 } else { usize::from(save) },
            "{log}"
        );
        let ir = std::fs::read_to_string(exe.with_extension("ll")).unwrap();
        let frames: Vec<_> = ir
            .lines()
            .filter(|l| l.contains("%fslot") && l.contains(" = alloca "))
            .collect();
        // A combined project can specialize the visitor and pass both captures directly.
        assert!(frames.len() <= usize::from(!retains), "{frames:?}");
        if let Some(frame) = frames.first() {
            assert!(frame.contains("[6 x i64], align 8"), "{frame}");
        }
    }
    common::cleanup(&dir);
}

#[test]
fn recursive_reentry() {
    for case in ["recursive", "explicit"] {
        for save in [false, true] {
            for retains in [false, true] {
                recursive(case, save, retains);
            }
        }
    }
}

#[test]
fn indirect_target_can_save() {
    let files = project_files("caller_storage", source("caller_storage", "indirect"));
    let (exit, _, _) = common::source_frontend::run_project_ir_at_scope(&files, false).unwrap();
    assert_eq!(exit, 0);
}

#[test]
fn cancellation_observes_live_capture() {
    let files = project_files("caller_storage", source("caller_storage", "cancel"));
    let (exit, output, _) =
        common::source_frontend::run_project_ir_at_scope(&files, false).unwrap();
    assert_eq!((exit, output.as_str()), (0, "C"));
}
