//! A synchronous join borrows its actions and transfers two owned results.
//! Check the actual native build under sequential and stealing schedules.
mod common;

use cinch::core::TargetProfile;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn check(case: &str, inspect: impl FnOnce(&str) -> usize) {
    let source = common::cinch_corpus::source("parallel_join", case);
    let dir = common::project("parallel_join", &[("Main.cinch", source)]);
    let exe = dir.join("program");
    assert_eq!(
        common::build_executable_with_profile(&dir, "Main.cinch", &exe, &TargetProfile::native())
            .expect("compile join fixture"),
        0
    );
    let expected = std::env::var_os("CINCH_TEST_STANDALONE")
        .map(|_| inspect(&std::fs::read_to_string(exe.with_extension("ll")).unwrap()));
    for threads in ["1", "2", "4"] {
        let mut child = Command::new(&exe)
            .env("CINCH_THREADS", threads)
            .env("CINCH_RC_DEBUG", "1")
            .env("CINCH_LEAK_CHECK", "1")
            .env("CINCH_ALLOC_STATS", "1")
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let limit = Instant::now() + Duration::from_secs(20);
        while child.try_wait().unwrap().is_none() {
            if Instant::now() >= limit {
                let _ = child.kill();
                let _ = child.wait();
                panic!("{case} failed to join with {threads} participants");
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let output = child.wait_with_output().unwrap();
        let log = String::from_utf8_lossy(&output.stderr);
        assert!(
            output.status.success() && log.contains("leaked=0"),
            "{case} with {threads} participants: {log}"
        );
        if let Some(blocks) = expected {
            let expected_count = format!("header-blocks={blocks}");
            assert!(
                log.split_whitespace().any(|token| token == expected_count),
                "{case} with {threads} participants: expected {blocks} heap objects, got {log}"
            );
        }
    }
    common::cleanup(&dir);
}

// Count allocations only in the joining function, excluding app stubs,
// opaque callback bodies and the allocator definitions themselves.
fn joins<'a>(ir: &'a str, owner: &str, count: usize) -> Vec<&'a str> {
    let prefix = format!(".Main.{owner}");
    let bodies: Vec<_> = ir
        .split("\ndefine ")
        .skip(1)
        .filter_map(|part| part.split_once("\n}").map(|(body, _)| body))
        .filter(|body| body.lines().next().unwrap().contains(&prefix))
        .filter(|body| body.contains("call i64 @cinch_par_both("))
        .collect();
    assert_eq!(bodies.len(), count, "join sites in {owner}");
    for body in &bodies {
        assert_eq!(body.matches("call i64 @cinch_par_both(").count(), 1);
        assert_eq!(slots(body, "%fslot.join"), 1, "{body}");
    }
    bodies
}

fn slots(body: &str, kind: &str) -> usize {
    body.lines()
        .filter(|line| line.trim_start().starts_with(kind) && line.contains(" = alloca "))
        .count()
}

fn actions(body: &str, raw_actions: usize) {
    assert_eq!(slots(body, "%fslot.action"), raw_actions, "{body}");
    assert_eq!(
        body.matches("call ptr @cinch.typed.alloc.closure(").count(),
        2 - raw_actions,
        "{body}"
    );
}

fn immediate(body: &str, raw_actions: usize) {
    actions(body, raw_actions);
    assert!(!body.contains("call ptr @cinch.typed.alloc.ctor."), "{body}");
}

#[test]
fn raw_actions_use_frame_slots_in_nested_and_repeated_joins() {
    check("raw", |ir| {
        let repeated = joins(ir, "advance", 1)[0];
        immediate(repeated, 2);
        let (entry, loop_body) = repeated.split_once("\nself.loop:").expect("tail loop");
        assert_eq!(slots(entry, "%fslot.action"), 2);
        assert_eq!(slots(entry, "%fslot.join"), 1);
        assert!(loop_body.contains("br label %self.loop"));
        for body in joins(ir, "nested", 2) {
            immediate(body, 2);
        }
        // The returned tuple escapes. Both actions still end at the join.
        let escape = joins(ir, "escape", 1)[0];
        actions(escape, 2);
        assert_eq!(escape.matches("call ptr @cinch.typed.alloc.ctor.").count(), 1);
        1
    });
}

#[test]
fn owned_results_survive_guard_failure_and_unused_fields_are_released() {
    check("managed", |ir| {
        immediate(joins(ir, "guarded", 1)[0], 2);
        immediate(joins(ir, "unused", 1)[0], 2);
        // The publishable right action captures a managed Box. Its heap
        // header lets the runtime mark that graph before another thread reads it.
        immediate(joins(ir, "capture", 1)[0], 1);
        // Three pairs of Box results, one captured Box and one heap action.
        8
    });
}

#[test]
fn returned_functions_outlive_the_join_frame() {
    check("callback", |ir| {
        immediate(joins(ir, "choose", 1)[0], 2);
        // Both joins construct two escaping functions, including the
        // unselected function whose reference must be dropped on exit.
        4
    });
}
