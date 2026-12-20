mod common;

use common::cinch_corpus::{fill, project_files, source};
use common::source_frontend::run_project_ir_at_scope;

fn check_dispatch(ir: &str, invoke: &str, short: &str, long: &str, case: &str) {
    // Limit the oracle to the consumer. Calls in producers and address
    // getters do not show which closure was actually invoked.
    // Constant arguments can produce several specialized copies of the
    // handwritten reference. Each copy must independently pass the oracle.
    let mut checked = 0;
    for def in ir.split("\ndefine ") {
        let header = def.lines().next().unwrap();
        let Some((_, suffix)) = header.split_once(&format!(".Main.{invoke}")) else {
            continue;
        };
        if !suffix.starts_with("\"(") && !suffix.starts_with("$pe") && !suffix.starts_with("#b\"(")
        {
            continue;
        }
        let body = def.split_once("\n}").unwrap().0;
        check_consumer(body, invoke, short, long, case);
        checked += 1;
    }
    assert!(checked > 0, "missing consumer {invoke}");
}

fn check_consumer(body: &str, invoke: &str, short: &str, long: &str, case: &str) {
    if case != "direct" {
        let (producer, helper) = if invoke == "invoke" {
            ("choose", "recover")
        } else {
            ("selectaction", "extractaction")
        };
        let (_, after_producer) = body.split_once(&format!(".Main.{producer}")).unwrap();
        assert!(
            after_producer.contains(&format!(".Main.{helper}")),
            "{body}"
        );
    }
    let mut targets = Vec::new();
    let mut indirect = 0;
    for line in body.lines().filter(|l| l.contains("call ")) {
        let callee = line
            .split_once('@')
            .expect("unexpected indirect call")
            .1
            .split_once('(')
            .unwrap()
            .0
            .trim_matches('"');
        if callee == "__apply" {
            indirect += 1;
        }
        if callee.starts_with('\\') {
            let raw = callee
                .split('\\')
                .skip(1)
                .map(|pair| u8::from_str_radix(pair, 16).unwrap())
                .collect();
            let name = String::from_utf8(raw).unwrap();
            let target = name.strip_suffix(".lent").unwrap_or(&name);
            if target.starts_with("fixture/") && !target.ends_with(".object-closure") {
                targets.push(target.to_owned());
            }
        }
    }
    targets.sort();
    let expected = if case == "mixed" {
        vec![]
    } else {
        vec![
            format!("fixture/layout_long.{long}"),
            format!("fixture/layout_short.{short}"),
        ]
    };
    assert_eq!(targets, expected, "{case} {body}");
    assert_eq!(indirect, usize::from(case == "mixed"), "{case} {body}");
    eprintln!("{case} {invoke} targets={targets:?} applies={indirect}");
}

#[test]
fn option_through_helper() {
    for case in ["client", "direct", "mixed"] {
        let files = project_files("lambda_targets", source("lambda_targets", case));
        for renamed in [false, true] {
            let inputs: Vec<_> = files
                .iter()
                .map(|(path, src)| {
                    let code = if renamed {
                        src.replace("make-short", "single-factory")
                            .replace("make-long", "pair-factory")
                            .replace("add-offset", "translate")
                            .replace("weighted", "score")
                            .replace("opaque-step", "computed")
                            .replace("choose", "selectaction")
                            .replace("recover", "extractaction")
                            .replace("invoke", "applychosen")
                    } else {
                        src.to_string()
                    };
                    (*path, code)
                })
                .collect();
            let refs: Vec<_> = inputs.iter().map(|(p, s)| (*p, s.as_str())).collect();
            let (exit, output, ir) = run_project_ir_at_scope(&refs, true).unwrap();
            assert_eq!((exit, output.as_str()), (0, ""), "{case} {renamed}");
            if common::external_frontend::configured().unwrap().is_some() {
                let (invoke, short, long) = if renamed {
                    ("applychosen", "translate", "score")
                } else {
                    ("invoke", "add-offset", "weighted")
                };
                check_dispatch(&ir, invoke, short, long, case);
            }
        }
    }
}

// The third target arrives after the original eight-pass budget in forward
// declaration order. Treating the first two as exhaustive used to read the
// short opaque closure as if it had two captures, then segfault.
#[test]
fn late_opaque_return() {
    for reverse in [false, true] {
        let mut entry = source("lambda_targets", "mixed").replace("opaque-step n", "relay0 n");
        entry.push_str(&relays(15, "opaque-step", reverse));
        let files = project_files("lambda_targets", &entry);
        let (exit, output, ir) = run_project_ir_at_scope(&files, true).unwrap();
        assert_eq!((exit, output.as_str()), (0, ""), "reverse={reverse}");
        if common::external_frontend::configured().unwrap().is_some() {
            check_dispatch(&ir, "invoke", "add-offset", "weighted", "mixed");
        }
    }
}

fn relays(depth: usize, last: &str, reverse: bool) -> String {
    let mut relays = Vec::new();
    for index in 0..depth {
        let next = if index + 1 == depth {
            last.to_owned()
        } else {
            format!("relay{}", index + 1)
        };
        relays.push(fill(
            source("lambda_targets", "relay"),
            &[("index", &index.to_string()), ("next", &next)],
        ));
    }
    if reverse {
        relays.reverse();
    }
    relays.concat()
}

// The export pass has an independent budget (24 rounds on seed, 8 on
// Stage 3). A provider may omit its summary, but cannot promise just shift.
#[test]
fn late_exported_target() {
    let entry = format!(
        "{}\n{}",
        source("lambda_targets", "provider"),
        relays(30, "scale", false)
    );
    let dir = common::project("late-exported-target", &[("Main.cinch", &entry)]);
    let obj = dir.join("provider.o");
    assert_eq!(
        common::drive(
            cinch::driver::Mode::EmitObject,
            &dir,
            "Main.cinch",
            Some(obj.clone())
        )
        .unwrap(),
        0
    );
    let metadata: serde_json::Value = serde_json::from_str(&common::object_metadata(&obj)).unwrap();
    let unit = metadata["units"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["symbol"] == "Main.choose")
        .unwrap();
    if unit["lss"]["ret_closed"] == true {
        assert_eq!(
            unit["lss"]["ret_targets"],
            serde_json::json!([["Main.scale", 1, 2], ["Main.shift", 1, 2]]),
            "{unit}"
        );
    }
    common::cleanup(&dir);
}
