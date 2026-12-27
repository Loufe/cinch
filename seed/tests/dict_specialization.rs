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
