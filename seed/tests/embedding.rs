mod common;

use common::cinch_corpus::{project_files, source};
use common::source_frontend::run_project_ir_at_scope;

#[test]
fn recursive_products() {
    let files = project_files("embedding", source("embedding", "recursive"));
    for renamed in [false, true] {
        let inputs: Vec<_> = files
            .iter()
            .map(|(path, text)| {
                let code = if renamed {
                    text.replace("grow", "deepen")
                        .replace("reset", "restart")
                        .replace("bump", "nudge")
                        .replace("advance", "shift")
                        .replace("drain", "consume")
                } else {
                    text.to_string()
                };
                (*path, code)
            })
            .collect();
        let refs: Vec<_> = inputs.iter().map(|(p, s)| (*p, s.as_str())).collect();
        let (exit, output, ir) = run_project_ir_at_scope(&refs, true).unwrap();
        assert_eq!((exit, output.as_str()), (0, ""));
        let (grow, reset, drain) = if renamed {
            (".deepen", ".restart", ".consume")
        } else {
            (".grow", ".reset", ".drain")
        };
        let definitions: Vec<_> = ir.split("define ").skip(1).collect();
        let family = |name: &str| {
            definitions
                .iter()
                .copied()
                .filter(|d| d.lines().next().unwrap().contains(name))
                .collect::<Vec<_>>()
        };
        if common::external_frontend::configured().unwrap().is_none() {
            let specialized = |name| {
                family(name)
                    .iter()
                    .any(|d| d.lines().next().unwrap().contains(".sp"))
            };
            assert!(!specialized(grow));
            assert!(specialized(reset));
            assert!(specialized(drain));
            for name in [grow, drain, ".manual"] {
                let loops = family(name)
                    .into_iter()
                    .filter(|body| body.matches("br label %bb0").count() == 2)
                    .count();
                assert_eq!(loops, 1, "{name}");
            }
            continue;
        }
        let growing = family(grow);
        assert!(growing
            .iter()
            .all(|d| !d.lines().next().unwrap().contains("$pe")));
        assert!(family(reset)
            .iter()
            .any(|d| d.lines().next().unwrap().contains("$pe")));
        for name in [grow, drain, ".manual"] {
            let workers = family(name);
            let loops: Vec<_> = workers
                .iter()
                .filter(|d| d.lines().next().unwrap().contains("#tail"))
                .collect();
            assert_eq!(loops.len(), 1, "{name}");
            let body = loops[0];
            assert_eq!(body.matches("br label %self.loop").count(), 2);
            if name == drain {
                assert!(body.lines().next().unwrap().contains("$pe"));
                assert!(!body.contains("@__apply") && !body.contains("call i64 %"));
            }
        }
    }
}

#[test]
fn let_aliased_and_nontail_growing_products_do_not_specialize_unboundedly() {
    let src = source("embedding", "let_and_nontail");
    let (exit, output, ir) = run_project_ir_at_scope(&[("Main.cinch", src)], true).unwrap();
    assert_eq!((exit, output.as_str()), (0, ""));
    if common::external_frontend::configured().unwrap().is_none() {
        return;
    }
    let definitions: Vec<_> = ir.split("define ").skip(1).collect();
    let has_pe = |needle: &str| {
        definitions
            .iter()
            .filter(|d| d.lines().next().unwrap().contains(needle))
            .any(|d| d.lines().next().unwrap().contains("$pe"))
    };
    assert!(!has_pe("grow$2dlet"), "let-aliased growing argument must not specialize");
    assert!(!has_pe("grow$2dnontail"), "non-tail growing argument must not specialize");
    assert!(has_pe("reset$2dlet"), "let-aliased non-growing constant shape should still specialize");
}
