mod common;

#[test]
fn validate_real_core_steps() {
    let dir = common::project(
        "loop_simulation",
        &[(
            "Main.cinch",
            include_str!("../../compiler/programs/Run.LoopSimulation.cinch"),
        )],
    );
    let result = common::run_executable(&dir, "Main.cinch");
    common::cleanup(&dir);
    assert_eq!(result.unwrap(), 0);
}
