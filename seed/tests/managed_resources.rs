//! Slice 3: external reclamation (`Managed a`, `LocalManaged a`, `Owned a`,
//! `with-managed` / `with-local-managed` / `with-owned` / `with-owned-mut`,
//! `owned-into-raw`, `ForeignPtr`).
//!
//! Routed 100% through `common::source_frontend` / `common::project` +
//! `common::build` for full parity testing on both the Rust seed and the
//! Stage 3 self-hosted compiler.

mod common;

use common::source_frontend::check_sources;
use std::process::Command;

fn expect_err(name: &str, src: &str, needles_any: &[&str]) {
    match check_sources(src, name) {
        Ok(()) => panic!("{name}: expected a compile error matching one of {needles_any:?}, but checked"),
        Err(e) => assert!(
            needles_any.iter().any(|n| e.contains(n)),
            "{name}: error {e:?} did not contain any of {needles_any:?}"
        ),
    }
}

fn expect_check(name: &str, src: &str) {
    if let Err(e) = check_sources(src, name) {
        panic!("{name}: expected the program to check, got {e}");
    }
}

fn bytes_allocated(stderr: &str) -> u64 {
    for line in stderr
        .lines()
        .filter(|line| line.starts_with("cinch-alloc-kind: "))
    {
        let mut fields = line.split_whitespace();
        let _ = fields.next();
        let Some(kind) = fields.next().and_then(|f| f.strip_prefix("kind=")) else {
            continue;
        };
        let Some(blocks) = fields.next().and_then(|f| f.strip_prefix("blocks=")) else {
            continue;
        };
        if kind == "bytes" {
            return blocks.parse().unwrap_or(0);
        }
    }
    0
}

fn finalized_blocks(stderr: &str) -> u64 {
    for line in stderr
        .lines()
        .filter(|line| line.starts_with("cinch-alloc-kind: "))
    {
        let mut fields = line.split_whitespace();
        let _ = fields.next();
        let Some(kind) = fields.next().and_then(|f| f.strip_prefix("kind=")) else {
            continue;
        };
        let Some(blocks) = fields.next().and_then(|f| f.strip_prefix("blocks=")) else {
            continue;
        };
        if kind == "finalized" {
            return blocks.parse().unwrap_or(0);
        }
    }
    0
}

fn run_managed_program(tag: &str, source: &str) -> (i32, String, String) {
    let dir = common::project(tag, &[("Main.cinch", source)]);
    let exe = common::build(&dir, "Main.cinch", "prog").expect("build managed program");
    let out = Command::new(&exe)
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_RC_DEBUG", "1")
        .env("CINCH_ALLOC_KINDS", "1")
        .env("CINCH_HEAP_LIMIT", "64M")
        .output()
        .expect("run managed program");
    let code = out.status.code().expect("exit code");
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    (code, stdout, stderr)
}

#[test]
fn managed_constructors_borrows_and_mutation_agree_on_seed_and_stage3() {
    let source = common::cinch_corpus::source(
        "managed_resources",
        "managed_constructors_borrows_and_mutation_agree_on_seed_and_stage3",
    );
    let (code, _, stderr) = run_managed_program("managed-constructors", source);
    assert_eq!(code, 0, "managed constructors/borrows/mutation\n{stderr}");
    assert!(
        stderr.contains("cinch-leak: live=0 immortal=0 leaked=0"),
        "{stderr}"
    );
    assert_eq!(finalized_blocks(&stderr), 3, "three finalized carriers\n{stderr}");
    assert_eq!(
        bytes_allocated(&stderr),
        0,
        "empty reclaimers allocate nothing\n{stderr}"
    );
}

#[test]
fn last_reference_runs_reclaimer_once_and_into_raw_disarms_it() {
    let dropped = common::cinch_corpus::source(
        "managed_resources",
        "last_reference_runs_reclaimer_once_and_into_raw_disarms_it",
    );
    let (code, _, stderr) = run_managed_program("managed-drop-reclaimer", dropped);
    assert_eq!(code, 7, "{stderr}");
    assert!(
        stderr.contains("cinch-leak: live=0 immortal=0 leaked=0"),
        "{stderr}"
    );
    assert_eq!(finalized_blocks(&stderr), 1, "{stderr}");
    assert_eq!(bytes_allocated(&stderr), 1, "the reclaimer ran once\n{stderr}");

    let disarmed = common::cinch_corpus::source(
        "managed_resources",
        "last_reference_runs_reclaimer_once_and_into_raw_disarms_it_2",
    );
    let (code, _, stderr) = run_managed_program("managed-into-raw-disarm", disarmed);
    assert_eq!(code, 7, "{stderr}");
    assert!(
        stderr.contains("cinch-leak: live=0 immortal=0 leaked=0"),
        "{stderr}"
    );
    assert_eq!(finalized_blocks(&stderr), 1, "{stderr}");
    assert_eq!(
        bytes_allocated(&stderr),
        0,
        "owned-into-raw must not run the reclaimer\n{stderr}"
    );
}

#[test]
fn local_managed_is_not_shareable_and_shared_managed_is_shareable() {
    expect_err(
        "local-managed-not-share",
        common::cinch_corpus::source(
            "managed_resources",
            "local_managed_is_not_shareable_and_shared_managed_is_shareable",
        ),
        &["Share", "shareable"],
    );
    expect_check(
        "managed-shareable-payload",
        common::cinch_corpus::source(
            "managed_resources",
            "local_managed_is_not_shareable_and_shared_managed_is_shareable_2",
        ),
    );
    expect_check(
        "foreign-ptr-alias",
        common::cinch_corpus::source(
            "managed_resources",
            "local_managed_is_not_shareable_and_shared_managed_is_shareable_3",
        ),
    );
}

#[test]
fn local_managed_task_capture_is_rejected_while_managed_checks() {
    let refused = common::cinch_corpus::source(
        "managed_resources",
        "local_managed_task_capture_is_rejected_while_managed_checks",
    );
    match check_sources(refused, "local-managed-task-capture") {
        Ok(()) => panic!("LocalManaged task capture must be rejected"),
        Err(e) => assert!(e.contains("shareable evidence") || e.contains("Share"), "{e:?}"),
    }
    expect_check(
        "managed-task-capture",
        common::cinch_corpus::source(
            "managed_resources",
            "local_managed_task_capture_is_rejected_while_managed_checks_2",
        ),
    );
}
