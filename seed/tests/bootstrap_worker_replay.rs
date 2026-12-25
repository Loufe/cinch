mod common;

#[test]
fn replay_worker_derivations_and_check_residual_cost_independently() {
    let source = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../compiler/programs/Run.WorkerReplay.cinch"
    ))
    .unwrap();
    let dir = common::project("worker_replay", &[("Main.cinch", &source)]);
    let result = common::run_executable(&dir, "Main.cinch");
    common::cleanup(&dir);
    assert_eq!(
        result.unwrap(),
        0,
        "1 derivation, 2 replay, 3 effects, 4 entry, 5 result, 6 back edge, 7 damaged trace, 8 cost"
    );
}
