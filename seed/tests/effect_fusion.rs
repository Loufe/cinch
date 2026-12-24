//! A throwing predicate splits a guarded fold into resume and cancellation paths.
mod common;

use common::cinch_corpus::{project_files, source};

#[test]
fn effectful_prefix() {
    for case in ["scan", "direct", "lookahead"] {
        let files = project_files("effect_fusion", source("effect_fusion", case));
        for renamed in [false, true] {
            let code: Vec<_> = files
                .iter()
                .map(|(path, src)| {
                    let text = if renamed {
                        src.replace("Pulse", "Tape")
                            .replace("scan", "generate")
                            .replace("drive", "reduce")
                            .replace("advance", "increment")
                            .replace("classify", "decide")
                            .replace("out", "value-now")
                            .replace("rest", "future")
                    } else {
                        src.to_string()
                    };
                    (*path, text)
                })
                .collect();
            let refs: Vec<_> = code.iter().map(|(p, s)| (*p, s.as_str())).collect();
            let (exit, output, ir) =
                common::source_frontend::run_project_files_with_ir(&refs).unwrap();
            assert_eq!(exit, 0, "{case}");
            assert_eq!(
                output,
                if case == "lookahead" {
                    "|1+23+|1+23+4!5|"
                } else {
                    "|1+23+|1+23+4!|"
                }
            );
            if common::external_frontend::configured().unwrap().is_none() {
                continue;
            }
            {
                let key = if renamed { ".reduce" } else { ".drive" };
                let worker = ir
                    .split("\ndefine ")
                    .filter_map(|s| s.split_once("\n}").map(|p| p.0))
                    .find(|body| {
                        body.lines().next().unwrap().contains(key) && body.contains("self.loop:")
                    })
                    .expect("residual loop");
                if case == "lookahead" {
                    assert!(
                        worker.contains("@__apply"),
                        "lookahead must keep its remainder"
                    );
                    continue;
                }
                assert!(!worker.contains("@__apply"), "{worker}");
                assert!(!worker.contains("cinch_alloc_shaped"), "{worker}");
                assert!(!worker.contains("alloc.ctor"), "{worker}");
                assert!(!worker.contains("@cinch_alloc_ctor"), "{worker}");
            }
        }
    }
}

#[test]
fn handled_effect_inside_consumer_loop_fuses_codata() {
    let src = source("effect_fusion", "handled_obs");
    let (exit, output, ir) =
        common::source_frontend::run_project_files_with_ir(&[("Main.cinch", src)]).unwrap();
    assert_eq!((exit, output.as_str()), (0, "+++!"));
    if common::external_frontend::configured().unwrap().is_none() {
        return;
    }
    assert!(!ir.contains("count$2dfrom"), "codata producer should be fused away");
    let worker = ir
        .split("\ndefine ")
        .filter_map(|s| s.split_once("\n}").map(|p| p.0))
        .find(|body| {
            let sig = body.lines().next().unwrap();
            sig.contains(".drive$worker")
                && !sig.contains(".lambda")
                && !sig.contains(".evd")
                && !sig.contains(".app")
        })
        .expect("residual drive worker");
    assert!(!worker.contains("@__apply"), "{worker}");
    assert!(!worker.contains("cinch_alloc_shaped"), "{worker}");
}
