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
    for name in [
        "alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta",
    ] {
        let marker = format!(".{name}$dict");
        let body = ir
            .split("\ndefine ")
            .find(|definition| {
                definition
                    .lines()
                    .next()
                    .is_some_and(|line| line.contains(&marker))
            })
            .unwrap_or_else(|| panic!("missing specialized {name}"));
        assert!(!body.contains("@__apply"), "indirect dispatch in {body}");
    }
}
