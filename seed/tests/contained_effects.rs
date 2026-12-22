//! Strict handler bindings need a caller continuation only for outward yields.
mod common;

fn function<'a>(ir: &'a str, name: &str) -> &'a str {
    let key = if name == "direct" {
        ".direct".to_string()
    } else {
        format!(".{name}\"(")
    };
    ir.split("\ndefine ")
        .find(|f| f.lines().next().unwrap().contains(&key))
        .unwrap_or_else(|| panic!("missing {name}"))
        .split_once("\n}")
        .unwrap()
        .0
}

#[test]
fn outward_control() {
    use common::cinch_corpus::{project_files, source};
    let files = project_files("contained_effects", source("contained_effects", "boundary"));
    for renamed in [false, true] {
        let inputs: Vec<_> = files
            .iter()
            .map(|(path, src)| {
                let code = if renamed {
                    src.replace("Pick", "Select")
                        .replace("pick", "select")
                        .replace("step", "visit")
                        .replace("once", "single")
                } else {
                    src.to_string()
                };
                (*path, code)
            })
            .collect();
        let refs: Vec<_> = inputs.iter().map(|(p, s)| (*p, s.as_str())).collect();
        let (exit, out, ir) =
            common::source_frontend::run_project_ir_at_scope(&refs, true).unwrap();
        assert_eq!((exit, out.as_str()), (0, "ABCABCACABBCABABCABABAB"));
        if common::external_frontend::configured().unwrap().is_none() {
            continue;
        }
        let mut extensions = Vec::new();
        for name in [
            "direct",
            if renamed { "single" } else { "once" },
            "zero",
            "twice",
            if renamed {
                "repeatvisit#loop"
            } else {
                "repeatstep#loop"
            },
            "opencall",
            "outward",
        ] {
            let body = function(&ir, name);
            let guards = body.matches("call i64 @cinch_ev_is_yielding(").count();
            let count = body.matches("call i64 @cinch_ev_yield_extend(").count();
            eprintln!("{name}: {guards} guards, {count} extensions");
            extensions.push(count);
        }
        // Open residual and yielding handler clause must retain their suffix.
        assert_eq!(extensions, [0, 0, 0, 0, 0, 1, 1]);
    }
}
