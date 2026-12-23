//! Check dependency interfaces and execution across separately built modules.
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
        std::process::Command::new(&exe).status().unwrap().code(),
        Some(7)
    );
    assert!(dir.join("build/Main.manifest.json").is_file());
    common::project_interface(&dir, "Main.cinch", "fixture/value");
    let emitted = dir.join("entry.ll");
    let status = common::drive_with_profile(
        cinch::driver::Mode::EmitIr,
        cinch::check::StageMode::Refresh,
        &dir,
        "Main.cinch",
        Some(emitted.clone()),
        &cinch::core::TargetProfile::native(),
    )
    .unwrap();
    assert_eq!(status, 0);
    if staged() {
        let build_ir = std::fs::read(exe.with_extension("ll")).unwrap();
        assert!(
            build_ir == std::fs::read(emitted).unwrap(),
            "standalone IR differs from the module build"
        );
    }
    std::fs::write(
        dir.join("fixture/value.cinch"),
        source("staged_project", "second"),
    )
    .unwrap();
    assert_eq!(common::run_executable(&dir, "Main.cinch").unwrap(), 11);
    assert_module_builds(&dir, 3, &["fixture__value"]);
    common::cleanup(&dir);
}

#[test]
fn parameterized_effect_and_its_operations_cross_a_module_boundary() {
    let dir = common::project(
        "staged_effect",
        &[
            ("Main.cinch", source("staged_project", "client")),
            ("fixture/reply.cinch", source("staged_project", "effect")),
        ],
    );
    assert_eq!(common::run_executable(&dir, "Main.cinch").unwrap(), 0);
    assert_module_builds(&dir, 1, &["fixture__reply"]);
    common::cleanup(&dir);
}

#[test]
fn single_entry_with_stdlib_imports_builds_dependency_layers() {
    let dir = common::project(
        "staged_stdlib",
        &[("Main.cinch", source("fold_loops", "buffered_throw"))],
    );
    assert_eq!(common::run_executable(&dir, "Main.cinch").unwrap(), 0);
    assert_module_builds(&dir, 1, &["effect__throw", "stream__fold"]);
    common::cleanup(&dir);
}

fn staged() -> bool {
    std::env::var_os("CINCH_TEST_STANDALONE").is_some()
        && common::external_frontend::configured().unwrap().is_some()
}

fn assert_module_builds(dir: &std::path::Path, expected: usize, modules: &[&str]) {
    if staged() {
        // Every invocation must compile real dependency modules.
        // The bundled frontend could also produce the same exit codes.
        let builds = std::fs::read_dir(dir.join(".cinch-self-tests")).unwrap();
        let mut count = 0;
        for build in builds {
            let path = build.unwrap().path();
            let receipt = std::fs::read(path.join("invocation.json")).unwrap();
            let receipt: serde_json::Value = serde_json::from_slice(&receipt).unwrap();
            assert_eq!(receipt["driver"], "module-build");
            for module in modules {
                let layer = path.join("modules").join(module).join("layer.cpk");
                assert!(layer.is_file(), "missing {}", layer.display());
            }
            count += 1;
        }
        assert_eq!(count, expected);
    }
}
