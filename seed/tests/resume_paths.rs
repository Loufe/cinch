//! Check invocation counts through direct and retained resumptions.
mod common;

fn check_clause(ir: &str, name: &str, entry: &str, masks: &str, captures: bool) {
    let key = format!(".{name}\"(");
    let body = ir
        .split("\ndefine ")
        .find(|f| f.lines().next().unwrap().contains(&key))
        .unwrap_or_else(|| panic!("missing {name}"))
        .split_once("\n}")
        .unwrap()
        .0;
    let pushes: Vec<_> = body
        .lines()
        .filter(|l| l.contains("call i64 @cinch_ev_push"))
        .collect();
    assert_eq!(pushes.len(), 1, "{name}");
    assert!(
        pushes[0].contains(entry) && pushes[0].ends_with(masks),
        "{name}: {pushes:?}"
    );
    if captures {
        assert_eq!(
            body.contains("call i64 @cinch_ev_id_closure("),
            name == "mixed",
            "{name}"
        );
    }
    assert_eq!(
        body.contains("call i64 @cinch_ev_take_yield_cont("),
        captures,
        "{name}"
    );
}

#[test]
fn normal_path_demand_and_escape() {
    use common::cinch_corpus::{project_files, source};
    let files = project_files("resume_paths", source("resume_paths", "paths"));
    for renamed in [false, true] {
        let inputs: Vec<_> = files
            .iter()
            .map(|(path, src)| {
                let code = if renamed {
                    src.replace("Pick", "Select")
                        .replace("pick", "select")
                        .replace("retain", "save")
                        .replace("exclusive", "alternative")
                        .replace("reply", "answer")
                } else {
                    src.to_string()
                };
                (*path, code)
            })
            .collect();
        let refs: Vec<_> = inputs.iter().map(|(p, s)| (*p, s.as_str())).collect();
        let (exit, out, ir) =
            common::source_frontend::run_project_ir_at_scope(&refs, true).unwrap();
        assert_eq!((exit, out.as_str()), (0, ""));
        if common::external_frontend::configured().unwrap().is_none() {
            continue;
        }
        let choice = if renamed { "alternative" } else { "exclusive" };
        for name in ["direct", choice, "shadow"] {
            check_clause(&ir, name, "@cinch_ev_push(", ", i64 0)", false);
        }
        check_clause(&ir, "discarded", "@cinch_ev_push(", ", i64 2)", false);
        for name in ["optional", "pending", "sequential"] {
            check_clause(&ir, name, "@cinch_ev_push_ex(", ", i64 0, i64 3)", true);
        }
        check_clause(&ir, "mixed", "@cinch_ev_push_ex(", ", i64 2, i64 5)", true);
        // A stored k needs synchronous dispatch. Bit zero must be clear.
        check_clause(&ir, "stored", "@cinch_ev_push_ex(", ", i64 0, i64 2)", true);
    }
}

#[test]
fn chained_identity_lets_stay_tail_resumptive() {
    let src = common::cinch_corpus::source("resume_paths", "chained_tail");
    let (exit, out, ir) =
        common::source_frontend::run_project_ir_at_scope(&[("Main.cinch", src)], true).unwrap();
    assert_eq!((exit, out.as_str()), (0, ""));
    if common::external_frontend::configured().unwrap().is_none() {
        return;
    }
    check_clause(&ir, "chained", "@cinch_ev_push(", ", i64 0)", false);
}
