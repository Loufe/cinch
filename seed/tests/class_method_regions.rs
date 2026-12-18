mod common;

use std::process::Command;

fn run_program(tag: &str, files: &[(&str, &str)]) -> i32 {
    let dir = common::project(tag, files);
    let exe = common::build(&dir, "Main.cinch", "prog").expect("build class-method region program");
    Command::new(&exe)
        .env("CINCH_LEAK_CHECK", "1")
        .output()
        .expect("run class-method region program")
        .status
        .code()
        .unwrap_or(-1)
}

#[test]
fn recursive_generic_class_method_constructs_tuple_through_region_quantifier() {
    let lib = common::cinch_corpus::source(
        "class_method_regions",
        "recursive_generic_class_method_constructs_tuple_through_region_quantifier",
    );
    let main = common::cinch_corpus::source(
        "class_method_regions",
        "recursive_generic_class_method_constructs_tuple_through_region_quantifier_2",
    );
    assert_eq!(
        run_program(
            "class-method-regions",
            &[("ProbeLib.cinch", lib), ("Main.cinch", main)]
        ),
        0
    );
}

#[test]
fn downstream_method_layouts_are_independent_of_local_calls() {
    let lib = common::cinch_corpus::source(
        "class_method_regions",
        "downstream_method_layouts_are_independent_of_local_calls",
    );
    let main = common::cinch_corpus::source(
        "class_method_regions",
        "downstream_method_layouts_are_independent_of_local_calls_2",
    );
    assert_eq!(
        run_program(
            "downstream-method-layouts",
            &[("ProbeLib.cinch", lib), ("Main.cinch", main)]
        ),
        7
    );
    let facade = common::cinch_corpus::source(
        "class_method_regions",
        "downstream_method_layouts_are_independent_of_local_calls_3",
    );
    assert_eq!(
        run_program(
            "transitive-method-layouts",
            &[
                ("SelectImpl.cinch", lib),
                ("ProbeLib.cinch", facade),
                ("Main.cinch", main),
            ]
        ),
        7
    );
}
