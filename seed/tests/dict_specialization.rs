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
    let mut defs = String::from(
        "signature Step a\n  step: a -> Int -> Int\n\n\
         #[noinline]\nloop: forall a. Step a => a -> Int -> Int -> Int\n\
         loop token n acc =\n  if n <= 0 then acc else loop token (n - 1) (step token acc)\n\n",
    );
    let mut unused = String::new();
    for i in 0..=16 {
        defs.push_str(&format!(
            "data Type{i} | Tag{i} Int\ninstance Step_Type{i}: Step Type{i}\n  step (Tag{i} x) y = x + y\n\n"
        ));
        if i < 16 {
            unused.push_str(&format!(
                "#[noinline]\ndead{i}: Int -> Int\ndead{i} n = loop (Tag{i} 1) n 0\n\n"
            ));
        }
    }
    let entry = "#[noinline]\nlive: Int -> Int\nlive n = loop (Tag16 1) n 0\n\nmain: Int\nmain = live 42\n\n";
    for (first, last) in [(unused.as_str(), entry), (entry, unused.as_str())] {
        let source = format!("{defs}{first}{last}");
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
