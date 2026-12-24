//! A bounded callback region ends before the request can suspend.
mod common;
use common::cinch_corpus::source;
use std::process::Command;

fn run(case: &str, mode: usize, renamed: bool) -> (usize, usize) {
    let code = |name| {
        let mut src = source("regions", name)
            .replace("main = run 0", &format!("main = run {mode}"))
            .replace(
                "result == 10",
                &format!("result == {}", [10, 402, 391][mode]),
            );
        if renamed {
            src = src
                .replace("walk", "visit")
                .replace("batch", "group")
                .replace("consume", "invoke")
                .replace("fixture/helper", "fixture/other")
                .replace("Checkpoint", "Gate")
                .replace("pause", "wait-for");
        }
        src
    };
    let module = if renamed {
        "fixture/other.cinch"
    } else {
        "fixture/helper.cinch"
    };
    let dir = common::project(
        "regions",
        &[("Main.cinch", &code(case)), (module, &code("helper"))],
    );
    let exe = dir.join("program");
    assert_eq!(
        common::build_executable_with_profile(
            &dir,
            "Main.cinch",
            &exe,
            &cinch::core::TargetProfile::native()
        )
        .unwrap(),
        0
    );
    let output = Command::new(&exe)
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_RC_DEBUG", "1")
        .env("CINCH_ALLOC_STATS", "1")
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&output.stderr);
    eprintln!("{case} mode={mode} renamed={renamed}: {log}");
    assert!(output.status.success() && log.contains("leaked=0"), "{log}");
    let blocks = log
        .split_once("header-blocks=")
        .unwrap()
        .1
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let mut count = 0;
    if common::external_frontend::configured().unwrap().is_some() {
        let ir = std::fs::read_to_string(exe.with_extension("ll")).unwrap();
        assert!(ir.contains("call i64 @cinch_ev_capture("));
        for function in ir.split("\ndefine ").skip(1) {
            let body = function.split_once("\n}").unwrap().0;
            let slots: Vec<_> = body
                .lines()
                .filter(|l| l.contains("%fslot") && l.contains(" = alloca "))
                .collect();
            if !slots.is_empty() {
                eprintln!("{} {slots:?}", body.lines().next().unwrap());
                count += slots.len();
                if case == "request" {
                    assert_eq!(slots.len(), 3);
                    assert!(!body.contains("call ptr @cinch_alloc_shaped("));
                    assert!(!body.contains("call i64 @cinch_ev_capture("));
                    assert!(!body.lines().next().unwrap().contains(".evk"));
                    assert!(slots.iter().all(|l| l.contains("[5 x i64]")));
                }
            }
        }
    }
    common::cleanup(&dir);
    (blocks, count)
}

#[test]
fn bounded_batch() {
    for renamed in [false, true] {
        for mode in 0..3 {
            let shared = run("shared", mode, renamed);
            let request = run("request", mode, renamed);
            let manual = run("manual", mode, renamed);
            assert_eq!(request.0, manual.0);
            assert!(shared.0 >= manual.0);
            if common::external_frontend::configured().unwrap().is_some() {
                assert_eq!(request.1, 3);
                assert_eq!(shared.1, 2, "second and third dead before yield must stack-allocate");
                assert!(shared.0 <= manual.0 + 16, "shared={} manual={}", shared.0, manual.0);
                assert_eq!(manual.1, 0);
            }
        }
    }
}
