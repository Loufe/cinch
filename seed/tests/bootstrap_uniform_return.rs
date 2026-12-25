//! Exercise the actual Stage 3 rewrite before PE, code generation or LLVM.
mod common;

#[test]
fn propagate_only_closed_agreement_and_retain_the_effectful_spine() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../compiler/programs/Run.UniformReturn.cinch"),
    )
    .unwrap();
    let dir = common::project("uniform_return_core", &[("Main.cinch", &source)]);
    let exe = common::build_executable(&dir, "Main.cinch", "uniform-return-core")
        .expect("build the Core rewrite probe");
    let out = std::process::Command::new(exe)
        .current_dir(&dir)
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_RC_DEBUG", "1")
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success() && log.contains("leaked=0"), "{out:?}");
    common::cleanup(&dir);
}
