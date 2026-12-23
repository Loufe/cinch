#[path = "common/mod.rs"]
mod common;

use cinch::check::StageMode;
use cinch::core::TargetProfile;
use cinch::driver::Mode;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const WEB_TYPES_SRC: &str = include_str!("../../packages/web/src/web/types.cinch");
const WEB_CODEC_SRC: &str = include_str!("../../packages/web/src/web/codec.cinch");
const WEB_HTML_SRC: &str = include_str!("../../packages/web/src/web/html.cinch");
const WEB_LIVE_TEMPLATE_SRC: &str = include_str!("../../packages/web/src/web/live/template.cinch");
const WEB_DIRECTIVE_SRC: &str = include_str!("../../packages/web/src/web/directive.cinch");
const WEB_API_SRC: &str = include_str!("../../packages/web/src/web/api.cinch");
const WEB_RESOURCE_KERNEL_SRC: &str =
    include_str!("../../packages/web/src/web/resource/kernel.cinch");
const WEB_RESOURCE_MACHINE_SRC: &str =
    include_str!("../../packages/web/src/web/resource/machine.cinch");
const WEB_CHANNEL_KERNEL_SRC: &str =
    include_str!("../../packages/web/src/web/channel/kernel.cinch");
const WEB_CHANNEL_PUBSUB_SRC: &str =
    include_str!("../../packages/web/src/web/channel/pub-sub.cinch");
const WEB_CHANNEL_PRESENCE_SRC: &str =
    include_str!("../../packages/web/src/web/channel/presence.cinch");
const WEB_CHANNEL_RUNTIME_SRC: &str =
    include_str!("../../packages/web/src/web/channel/runtime.cinch");
const WEB_LIVE_VIEW_SRC: &str = include_str!("../../packages/web/src/web/live/view.cinch");
const WEB_SERVER_SRC: &str = include_str!("../../packages/web/src/web/server.cinch");
const WEB_SCALE_SRC: &str = include_str!("../../packages/web/src/web/scale.cinch");
const WEB_SIM_SRC: &str = include_str!("../../packages/web/src/web/sim.cinch");
const WEB_FACADE_SRC: &str = include_str!("../../packages/web/src/web.cinch");

const TEST_WEB_SRC: &str = include_str!("../../packages/web/tests/test-web.cinch");
const TODO_LIVE_SRC: &str = include_str!("../../packages/web/examples/todo-live.cinch");
const SCALE_2M_SRC: &str = include_str!("../../packages/web/examples/scale2-m.cinch");

static NEXT_DIR_ID: AtomicU64 = AtomicU64::new(0);

fn fresh_web_project(prefix: &str, main_src: &str) -> (PathBuf, PathBuf) {
    let seq = NEXT_DIR_ID.fetch_add(1, Ordering::Relaxed);
    let dir =
        std::env::temp_dir().join(format!("cinch_web_{prefix}_{}_{}", std::process::id(), seq));
    let _ = std::fs::remove_dir_all(&dir);

    let files: &[(&str, &str)] = &[
        ("app/web/types.cinch", WEB_TYPES_SRC),
        ("app/web/codec.cinch", WEB_CODEC_SRC),
        ("app/web/html.cinch", WEB_HTML_SRC),
        ("app/web/live/template.cinch", WEB_LIVE_TEMPLATE_SRC),
        ("app/web/directive.cinch", WEB_DIRECTIVE_SRC),
        ("app/web/api.cinch", WEB_API_SRC),
        ("app/web/resource/kernel.cinch", WEB_RESOURCE_KERNEL_SRC),
        ("app/web/resource/machine.cinch", WEB_RESOURCE_MACHINE_SRC),
        ("app/web/channel/kernel.cinch", WEB_CHANNEL_KERNEL_SRC),
        ("app/web/channel/pub-sub.cinch", WEB_CHANNEL_PUBSUB_SRC),
        ("app/web/channel/presence.cinch", WEB_CHANNEL_PRESENCE_SRC),
        ("app/web/channel/runtime.cinch", WEB_CHANNEL_RUNTIME_SRC),
        ("app/web/live/view.cinch", WEB_LIVE_VIEW_SRC),
        ("app/web/server.cinch", WEB_SERVER_SRC),
        ("app/web/scale.cinch", WEB_SCALE_SRC),
        ("app/web/sim.cinch", WEB_SIM_SRC),
        ("app/web.cinch", WEB_FACADE_SRC),
        ("app/Main.cinch", main_src),
    ];

    for (rel, content) in files {
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .unwrap_or_else(|e| panic!("failed to create {}: {e}", parent.display()));
        }
        std::fs::write(&path, content)
            .unwrap_or_else(|e| panic!("failed to write {}: {e}", path.display()));
    }

    let entry = dir.join("app").join("Main.cinch");
    (dir, entry)
}

fn build_and_run_leaks_clean(prefix: &str, main_src: &str) {
    let (dir, _entry) = fresh_web_project(prefix, main_src);
    let exe = dir.join("build").join("main");
    if let Some(parent) = exe.parent() {
        std::fs::create_dir_all(parent)
            .unwrap_or_else(|e| panic!("failed to create {}: {e}", parent.display()));
    }

    let build_res = common::drive_with_profile(
        Mode::Build,
        StageMode::Refresh,
        &dir,
        "app/Main.cinch",
        Some(exe.clone()),
        &TargetProfile::native(),
    );
    assert_eq!(
        build_res.map_err(|e| e.to_string()),
        Ok(0),
        "failed to build web project `{prefix}`"
    );

    let output = Command::new(&exe)
        .env("CINCH_RC_DEBUG", "1")
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_HEAP_LIMIT", "128M")
        .output()
        .unwrap_or_else(|e| panic!("failed to execute {}: {e}", exe.display()));

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(0),
        "`{prefix}` exited with {:?}\nstdout:\n{stdout}\nstderr:\n{stderr}",
        output.status.code()
    );
    assert!(
        stderr.contains("leaked=0"),
        "`{prefix}` leaked blocks (expected `leaked=0` in stderr):\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );

    common::cleanup(&dir);
}

#[test]
fn web_test_suite_passes_leak_free() {
    build_and_run_leaks_clean("test_web", TEST_WEB_SRC);
}

#[test]
fn web_todo_live_example_runs_leak_free() {
    build_and_run_leaks_clean("todo_live", TODO_LIVE_SRC);
}

#[test]
fn web_scale_2m_example_runs_leak_free() {
    build_and_run_leaks_clean("scale_2m", SCALE_2M_SRC);
}

#[test]
fn web_facade_and_ws_echo_roundtrip_runs_leak_free() {
    let facade_smoke_src = include_str!("../../packages/web/tests/facade.cinch");
    build_and_run_leaks_clean("web_facade_smoke", facade_smoke_src);
}
