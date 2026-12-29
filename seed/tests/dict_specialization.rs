mod common;

use common::{cinch_corpus, external_frontend, source_frontend};

#[test]
fn nested_instance_reaches_the_back_edge_of_a_long_cycle() {
    let source = cinch_corpus::source("dict_specialization", "cycle");
    let (code, _, ir) = source_frontend::run_project_with_ir(source).unwrap();
    assert_eq!(code, 42);
    if external_frontend::configured().unwrap().is_none() {
        return;
    }
    let names = [
        "alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta",
    ];
    for (name, next) in names.iter().zip(names.iter().cycle().skip(1)) {
        let marker = format!(".{name}$dict");
        let workers: Vec<_> = ir
            .split("\ndefine ")
            .filter(|definition| {
                definition
                    .lines()
                    .next()
                    .is_some_and(|line| line.contains(&marker))
            })
            .map(|definition| definition.split("\n}").next().unwrap())
            .collect();
        // Inspect both the entry wrapper and its private tail worker.
        let edge = format!(".{next}$dict");
        assert!(
            workers.iter().any(|body| body.contains(&edge)),
            "missing specialized edge from {name} to {next}"
        );
        for body in workers {
            assert!(!body.contains("@__apply"), "indirect dispatch in {body}");
        }
    }
}

#[test]
fn unused_callers_cannot_starve_a_live_dictionary_worker() {
    // More distinct keys than both old eight-worker budgets combined.
    let template = cinch_corpus::source("dict_specialization", "demand");
    let instance = cinch_corpus::source("dict_specialization", "demand_2");
    let caller = cinch_corpus::source("dict_specialization", "demand_3");
    let render = |text, i: usize| cinch_corpus::fill(text, &[("i", &i.to_string())]);
    let instances = (0..=16)
        .map(|i| render(instance, i))
        .collect::<Vec<_>>()
        .join("\n");
    let unused = (0..16)
        .map(|i| render(caller, i))
        .collect::<Vec<_>>()
        .join("\n");
    for (before, after) in [(unused.as_str(), ""), ("", unused.as_str())] {
        let source = cinch_corpus::fill(
            template,
            &[
                ("instances", &instances),
                ("before", before),
                ("after", after),
            ],
        );
        let (code, _, ir) = source_frontend::run_project_with_ir(&source).unwrap();
        assert_eq!(code, 42);
        if external_frontend::configured().unwrap().is_some() {
            assert!(ir
                .lines()
                .any(|line| line.contains("call ") && line.contains(".loop$dict")));
            assert!(!ir
                .lines()
                .any(|line| line.contains("call ") && line.contains(".loop.r")));
        }
    }
}
