//! Exercise the same project with a changed dependency and an unchanged entry.
mod common;
use common::cinch_corpus::source;

#[test]
fn build_uses_the_current_dependency_and_publishes_its_interface() {
    let dir = common::project(
        "staged_project",
        &[
            ("Main.cinch", source("staged_project", "main")),
            ("fixture/value.cinch", source("staged_project", "first")),
        ],
    );
    let exe = common::build(&dir, "Main.cinch", "answer").unwrap();
    assert_eq!(
        std::process::Command::new(exe).status().unwrap().code(),
        Some(7)
    );
    assert!(dir.join("build/Main.manifest.json").is_file());
    common::project_interface(&dir, "Main.cinch", "fixture/value");
    std::fs::write(
        dir.join("fixture/value.cinch"),
        source("staged_project", "second"),
    )
    .unwrap();
    assert_eq!(common::run_executable(&dir, "Main.cinch").unwrap(), 11);
    if std::env::var_os("CINCH_TEST_STANDALONE").is_some()
        && common::external_frontend::configured().unwrap().is_some()
    {
        // Both invocations must have compiled real dependency modules.
        // The bundled frontend could also produce the two exit codes.
        let builds = std::fs::read_dir(dir.join(".cinch-self-tests")).unwrap();
        let mut count = 0;
        for build in builds {
            let path = build.unwrap().path();
            let receipt = std::fs::read(path.join("invocation.json")).unwrap();
            let receipt: serde_json::Value = serde_json::from_slice(&receipt).unwrap();
            assert_eq!(receipt["driver"], "module-build");
            assert!(path.join("modules/fixture__value/layer.cpk").is_file());
            count += 1;
        }
        assert_eq!(count, 2);
    }
    common::cleanup(&dir);
}
