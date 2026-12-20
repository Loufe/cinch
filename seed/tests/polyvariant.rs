//! Admission under callback pressure across a compiled module boundary.
mod common;

use common::cinch_corpus::{project_files, source};
use common::source_frontend::run_project_ir_at_scope;

fn check(case: &str, renamed: bool) {
    let files = project_files("polyvariant", source("polyvariant", case));
    let inputs: Vec<_> = files
        .iter()
        .map(|(path, text)| {
            let code = if renamed {
                text.replace("drain", "consume")
                    .replace("via-", "using-")
                    .replace("kiwi", "silver")
                    .replace("lime", "gold")
            } else {
                text.to_string()
            };
            (*path, code)
        })
        .collect();
    let refs: Vec<_> = inputs.iter().map(|(p, s)| (*p, s.as_str())).collect();
    let (exit, output, ir) = run_project_ir_at_scope(&refs, true).unwrap();
    assert_eq!((exit, output.as_str()), (0, ""));
    if common::external_frontend::configured().unwrap().is_none() {
        return;
    }
    let driver = if renamed { ".consume" } else { ".drain" };
    let trial = ir
        .split("define ")
        .find(|d| d.lines().next().unwrap_or("").contains(".trial\""))
        .unwrap();
    let calls: Vec<_> = trial
        .lines()
        .filter(|l| l.contains("call "))
        .filter_map(|l| {
            l.split_once(driver)?
                .1
                .split_once('"')
                .map(|(suffix, _)| suffix)
        })
        .collect();
    let repeated = case == "pressure";
    assert_eq!(calls.len(), if repeated { 18 } else { 14 });
    let workers: Vec<_> = ir
        .split("define ")
        .filter(|d| {
            let header = d.lines().next().unwrap_or("");
            header.contains(driver) && header.contains("$pe") && header.contains("#tail")
        })
        .collect();
    assert_eq!(workers.len(), if repeated { 6 } else { 4 }, "{calls:?}");
    for worker in workers {
        assert_eq!(worker.matches("br label %self.loop").count(), 2);
        assert!(!worker.contains("@__apply") && !worker.contains("call i64 %"));
        // One direct imported operation, with no tag-dispatch alternatives.
        assert_eq!(worker.matches(r#"call i64 @""#).count(), 1);
    }
    // The independent LSS pass may take four further shapes. Late misses
    // must share the unspecialized driver even after both budgets fill.
    let late = if repeated { 14 } else { 12 };
    assert_eq!(calls[late], calls[late + 1]);
    assert!(!calls[late].contains('$'), "{calls:?}");
    if repeated {
        assert_ne!(calls[10], calls[11]);
        for i in [10, 11] {
            assert!(calls[i].starts_with("$pe"), "{calls:?}");
            assert_eq!(calls[i], calls[i + 2]);
            assert_eq!(calls[i], calls[i + 6]);
        }
    }
}

#[test]
fn repeated_callbacks_displace_singletons() {
    check("pressure", false);
    check("pressure", true);
}

#[test]
fn revisiting_singletons_does_not_count_as_reuse() {
    check("singletons", false);
    check("singletons", true);
}
