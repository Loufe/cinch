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
    for line in stderr.lines().filter(|line| line.starts_with("cinch-alloc-kind: ")) {
        let mut fields = line.split_whitespace();
        let _ = fields.next();
        let Some(kind) = fields.next().and_then(|f| f.strip_prefix("kind=")) else { continue };
        let Some(blocks) = fields.next().and_then(|f| f.strip_prefix("blocks=")) else { continue };
        if kind == "bytes" {
            return blocks.parse().unwrap_or(0);
        }
    }
    0
}

fn finalized_blocks(stderr: &str) -> u64 {
    for line in stderr.lines().filter(|line| line.starts_with("cinch-alloc-kind: ")) {
        let mut fields = line.split_whitespace();
        let _ = fields.next();
        let Some(kind) = fields.next().and_then(|f| f.strip_prefix("kind=")) else { continue };
        let Some(blocks) = fields.next().and_then(|f| f.strip_prefix("blocks=")) else { continue };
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
    let source = r#"
import foreign/managed

release: ReclaimFn Int
release _ = ()

main: Int
main = do
  let shared = managed-new (20: Int) release
  let local = local-managed-new (11: Int) (\x -> ())
  let owned = owned-new (5: Int) (\x -> ())
  a <- with-managed shared (\r -> copyOut r)
  b <- with-local-managed local (\r -> copyOut r)
  c <- with-owned owned (\r -> copyOut r)
  d <- with-owned-mut owned (\m -> do
      refSet m 10
      copyOut m)
  let raw = owned-into-raw owned
  if a == 20 && b == 11 && c == 5 && d == 10 && raw == 10 then 0 else 1
"#;
    let (code, _, stderr) = run_managed_program("managed-constructors", source);
    assert_eq!(code, 0, "managed constructors/borrows/mutation\n{stderr}");
    assert!(stderr.contains("cinch-leak: live=0 immortal=0 leaked=0"), "{stderr}");
    assert_eq!(finalized_blocks(&stderr), 3, "three finalized carriers\n{stderr}");
    assert_eq!(bytes_allocated(&stderr), 0, "empty reclaimers allocate nothing\n{stderr}");
}

#[test]
fn last_reference_runs_reclaimer_once_and_into_raw_disarms_it() {
    let dropped = r#"
import foreign/managed

main: Int
main =
  let m = managed-new (7: Int) (\x -> let b = bytes-new 1 in ()) in
  with-managed m (\r -> copyOut r)
"#;
    let (code, _, stderr) = run_managed_program("managed-drop-reclaimer", dropped);
    assert_eq!(code, 7, "{stderr}");
    assert!(stderr.contains("cinch-leak: live=0 immortal=0 leaked=0"), "{stderr}");
    assert_eq!(finalized_blocks(&stderr), 1, "{stderr}");
    assert_eq!(bytes_allocated(&stderr), 1, "the reclaimer ran once\n{stderr}");

    let disarmed = r#"
import foreign/managed

main: Int
main =
  let o = owned-new (7: Int) (\x -> let b = bytes-new 1 in ()) in
  owned-into-raw o
"#;
    let (code, _, stderr) = run_managed_program("managed-into-raw-disarm", disarmed);
    assert_eq!(code, 7, "{stderr}");
    assert!(stderr.contains("cinch-leak: live=0 immortal=0 leaked=0"), "{stderr}");
    assert_eq!(finalized_blocks(&stderr), 1, "{stderr}");
    assert_eq!(bytes_allocated(&stderr), 0, "owned-into-raw must not run the reclaimer\n{stderr}");
}

#[test]
fn local_managed_is_not_shareable_and_shared_managed_is_shareable() {
    expect_err(
        "local-managed-not-share",
        r#"
import foreign/managed

needs-share: forall a. (Share a) => a -> Int
needs-share x = 0

main: Int
main = needs-share (local-managed-new (1: Int) (\x -> ()))
"#,
        &["Share", "shareable"],
    );
    expect_check(
        "managed-shareable-payload",
        r#"
import foreign/managed

needs-share: forall a. (Share a) => a -> Int
needs-share x = 0

main: Int
main = needs-share (managed-new (1: Int) (\x -> ()))
"#,
    );
    expect_check(
        "foreign-ptr-alias",
        r#"
import foreign/managed
import foreign/ptr

alias-ptr: ForeignPtr Int -> Managed (Ptr Int)
alias-ptr p = p

main: Int
main = 0
"#,
    );
}

#[test]
fn local_managed_task_capture_is_rejected_while_managed_checks() {
    let refused = r#"
import foreign/managed

work: forall r. LocalManaged Int -> [Async r, IO r, Cancel r] Result Int Int
work m = withScope $ \s -> do
  h <- spawn s (Ok (with-local-managed m (\r -> copyOut r)))
  joinAllOrCancel s h

main: Int
main = 0
"#;
    match check_sources(refused, "local-managed-task-capture") {
        Ok(()) => panic!("LocalManaged task capture must be rejected"),
        Err(e) => assert!(e.contains("shareable evidence") || e.contains("Share"), "{e:?}"),
    }
    expect_check(
        "managed-task-capture",
        r#"
import foreign/managed

work: forall r. Managed Int -> [Async r, IO r, Cancel r] Result Int Int
work m = withScope $ \s -> do
  h <- spawn s (Ok (with-managed m (\r -> copyOut r)))
  joinAllOrCancel s h

main: Int
main = 0
"#,
    );
}
