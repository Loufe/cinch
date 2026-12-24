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
        if callee == "__apply" || callee.starts_with("__apply.") {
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

fn zero_cap_relays(depth: usize) -> String {
    let mut relays = Vec::new();
    for index in 0..depth {
        let next = if index + 1 == depth {
            "dbl0".to_owned()
        } else {
            format!("zrelay{} n", index + 1)
        };
        relays.push(fill(
            source("lambda_targets", "zero_cap_relay"),
            &[("index", &index.to_string()), ("next", &next)],
        ));
    }
    relays.concat()
}

// Both seed and Stage 3 run 24 export summary rounds (CT-001) and track
// capture-source slot projections across `case` and `let` aliases (CT-091).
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
        let targets = unit["lss"]["ret_targets"].as_array().unwrap();
        assert_eq!(targets.len(), 2, "{unit}");
        assert_eq!(targets[0][0], "Main.scale", "{unit}");
        assert_eq!(targets[1][0], "Main.shift", "{unit}");
    }
    common::cleanup(&dir);

    if common::external_frontend::configured().unwrap().is_some() {
        // 15 relays (> old 8-round Stage 3 cap, <= 24-round cap) must converge
        // and publish a closed export summary on Stage 3 (CT-001).
        let entry15 = format!(
            "{}\n{}",
            source("lambda_targets", "zero_cap_provider"),
            zero_cap_relays(15)
        );
        let dir15 = common::project("zero-cap-15-relay", &[("Main.cinch", &entry15)]);
        let obj15 = dir15.join("provider.o");
        assert_eq!(
            common::drive(
                cinch::driver::Mode::EmitObject,
                &dir15,
                "Main.cinch",
                Some(obj15.clone())
            )
            .unwrap(),
            0
        );
        let meta15: serde_json::Value =
            serde_json::from_str(&common::object_metadata(&obj15)).unwrap();
        let unit15 = meta15["units"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["symbol"] == "Main.choose0")
            .unwrap();
        assert_eq!(unit15["lss"]["ret_closed"], serde_json::json!(true), "{unit15}");
        let targets15 = unit15["lss"]["ret_targets"].as_array().unwrap();
        assert_eq!(targets15.len(), 2, "{unit15}");
        assert_eq!(targets15[0][0], "Main.dbl0", "{unit15}");
        assert_eq!(targets15[1][0], "Main.inc0", "{unit15}");
        common::cleanup(&dir15);

        let dir = common::project(
            "case-alias-provider",
            &[("Main.cinch", source("lambda_targets", "case_alias_provider"))],
        );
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
        let metadata: serde_json::Value =
            serde_json::from_str(&common::object_metadata(&obj)).unwrap();
        let unit = metadata["units"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["symbol"] == "Main.choose-case")
            .unwrap();
        assert_eq!(unit["lss"]["ret_closed"], serde_json::json!(true), "{unit}");
        assert_eq!(
            unit["lss"]["ret_targets"],
            serde_json::json!([["Main.scale", 1, 2], ["Main.shift", 1, 2]]),
            "{unit}"
        );
        assert_eq!(
            unit["lss"]["ret_capture_params"],
            serde_json::json!([[1], [1]]),
            "expected capture slots [[1], [1]] in {unit}"
        );
        common::cleanup(&dir);
    }
}
