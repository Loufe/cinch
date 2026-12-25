//! A scalar call and a publishing edge can share strict operands.
mod common;

use common::cinch_corpus::{project_files, source};
use std::process::Command;

fn run(case: &str, renamed: bool, save: bool) -> (String, usize) {
    let files = project_files("scalar_callback", source("scalar_callback", case));
    let inputs: Vec<_> = files
        .iter()
        .map(|(name, text)| {
            let mut code = text.to_string();
            if save {
                code = code.replace("7 0 0 of", "7 0 1 of");
            }
            if renamed {
                code = code
                    .replace("combine", "affine")
                    .replace("walk", "drive")
                    .replace("action", "step");
            }
            (*name, code)
        })
        .collect();
    let refs: Vec<_> = inputs.iter().map(|(p, s)| (*p, s.as_str())).collect();
    let dir = common::project("scalar_callback", &refs);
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
    assert!(
        out.status.code() == Some(i32::from(save || case == "both")) && log.contains("leaked=0"),
        "{case}: {log}"
    );
    eprintln!("{case} save={save} renamed={renamed} {log}");
    let count = log
        .split_once("header-blocks=")
        .unwrap()
        .1
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let ir = std::fs::read_to_string(exe.with_extension("ll")).unwrap();
    common::cleanup(&dir);
    (ir, count)
}

fn worker<'a>(ir: &'a str, name: &str) -> &'a str {
    ir.split("\ndefine ")
        .skip(1)
        .find(|body| body.lines().next().unwrap().contains(name))
        .unwrap_or_else(|| panic!("missing {name}"))
        .split_once("\n}")
        .unwrap()
        .0
}

#[test]
fn materialize_only_on_escape() {
    for renamed in [false, true] {
        for save in [false, true] {
            let (ir, count) = run("loop", renamed, save);
            let (manual, expected) = run("manual", renamed, save);
            assert_eq!(count, expected);
            if common::external_frontend::configured().unwrap().is_some() {
                let name = if renamed { ".drive" } else { ".walk" };
                let body = worker(&ir, name);
                let reference = worker(&manual, name);
                assert_eq!(count, if save { 2 } else { 0 });
                assert_eq!(
                    body.matches("alloca ").count(),
                    reference.matches("alloca ").count()
                );
                assert!(!body.contains("%fslot"));
                assert_eq!(body.matches("br label %self.loop").count(), 2);
                for slot in ["%arg1.slot", "%arg2.slot"] {
                    assert_eq!(
                        body.lines()
                            .filter(|l| l.contains("store i64") && l.ends_with(slot))
                            .count(),
                        2
                    );
                }
                let callee = if renamed {
                    "worker.affine"
                } else {
                    "worker.combine"
                };
                // Ownership lowering may select the borrowed worker. Both
                // entries must receive the scalar captures in this order.
                let direct = ["", ".lent"].iter().any(|suffix| {
                    let encoded: String = format!("{callee}{suffix}")
                        .bytes()
                        .map(|b| format!("\\{b:02X}"))
                        .collect();
                    body.contains(&format!(
                        "call i64 @\"{encoded}\"(i64 %arg1, i64 %arg2, i64 %arg0)"
                    ))
                });
                assert!(direct, "{body}");
            }
        }
        let (_, escaped) = run("both", renamed, false);
        assert!(escaped > 0);
    }
}
