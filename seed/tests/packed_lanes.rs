//! CT-213. Both frontends must preserve wrapping arithmetic and IO order.
//! Check Stage 3 worker bodies before LLVM can vectorize scalar operations.
mod common;

use common::cinch_corpus::source;
use common::source_frontend::run_project_build;

fn worker<'a>(ir: &'a str, name: &str) -> &'a str {
    let symbol = format!("@\"cinch.typed.m.Main.{name}#tail\"(");
    ir.split("\ndefine ")
        .skip(1)
        .find(|body| body.lines().next().unwrap().contains(&symbol))
        .and_then(|body| body.split_once("\n}"))
        .unwrap_or_else(|| panic!("missing loop worker {symbol}"))
        .0
}

#[test]
fn independent_groups() {
    let fixture = source("packed_lanes", "independent_groups");
    let (exit, trace, ir) = run_project_build(
        &[("Main.cinch", fixture)],
        b"",
        &[],
        false,
        |exe| {
            if common::external_frontend::configured()?.is_some() {
                std::fs::read_to_string(exe.with_extension("ll"))
                    .map(Some)
                    .map_err(|error| error.to_string())
            } else {
                Ok(None)
            }
        },
    )
    .unwrap();
    assert_eq!((exit, trace.as_str()), (0, "ab"));
    let Some(ir) = ir else { return };

    let packed = worker(&ir, "independent");
    for op in ["mul", "add"] {
        let instruction = format!(" = {op} <4 x i32> ");
        assert_eq!(packed.matches(instruction.as_str()).count(), 1, "{packed}");
    }
    assert_eq!(packed.matches("extractelement <4 x i32>").count(), 4, "{packed}");

    for name in ["dependent", "observed", "remainder", "shifts"] {
        let body = worker(&ir, name);
        assert!(!body.contains("<4 x i32>"), "{name} packed unexpectedly\n{body}");
    }
}
