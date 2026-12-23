//! Behavioral CLI port of test_builtin_test_runner.py (source-presence assertions removed).
#[path = "support/builtin_cli.rs"] mod support;
use support::*;
use std::{collections::BTreeSet, fs, process::Command, time::{Duration, Instant}};
#[test]
fn test_all_return_types_private_tests_io_and_leak_check() {
    let s = Suite::new(); let source = s.source("Math.cinch", &s.with_test_library(&s.fixture("builtin_test_runner_tests", "Math")));
    let p = s.run(&[], "test", &["--clang", &clang(), "-j", "4", "--leak-check"], &source, "math"); p.code(0); p.has("7 tests run: 7 passed, 0 failed");
    for name in ["test-int", "test-bool", "test-unit", "test-result", "test-check", "test-check-list", "test-io"] { p.has(&format!("Math.{name}")); }
}
#[test]
fn test_list_filter_expressions_ignored_and_partitions() {
    let s = Suite::new(); let source = s.source("Suite.cinch", &s.fixture("builtin_test_runner_tests", "Suite"));
    let p = s.run(&[], "test", &["--list-json"], &source, "suite"); p.code(0); let doc = p.json(); assert_eq!(doc.get_i64("count"), Some(5));
    let by_name = |name| rows(&doc, "tests").iter().find(|r| r.get_str("name") == Some(name)).unwrap();
    assert_eq!(by_name("Alpha.t-ignored").get_bool("ignored"), Some(true)); assert_eq!(by_name("Alpha.t-ignored").get_str("ignore_reason"), Some("waiting on upstream"));
    assert_eq!(by_name("Alpha.t-two").get_bool("serial"), Some(true)); assert_eq!(field(by_name("Alpha.t-two"), "tags").as_array().unwrap()[0].as_str(), Some("slow")); assert_eq!(by_name("Beta.t-four").get_bool("should_fail"), Some(true));
    let p = s.run(&[], "test", &["--list", "-E", "module(Alpha) and not tag(slow) and not ignored()"], &source, "suite"); p.code(0); p.has("Alpha.t-one"); for name in ["Alpha.t-two", "Alpha.t-ignored", "Beta.t-three"] { p.lacks(name); }
    let p = s.run(&[], "test", &["--list", "-E", "all() - tag(fast)"], &source, "suite"); p.code(0); p.lacks("Alpha.t-one"); p.lacks("Beta.t-three"); p.has("Alpha.t-two"); p.has("Beta.t-four");
    let names = |d: &cinch_bootstrap::json::Json| -> BTreeSet<String> { rows(d, "tests").iter().map(|r| r.get_str("name").unwrap().to_owned()).collect() };
    let p1 = s.run(&[], "test", &["--list-json", "--partition", "count:1/2"], &source, "suite"); p1.code(0);
    let p2 = s.run(&[], "test", &["--list-json", "--partition", "count:2/2"], &source, "suite"); p2.code(0);
    let a = names(&p1.json()); let b = names(&p2.json()); assert!(a.is_disjoint(&b)); assert_eq!(a.union(&b).cloned().collect::<BTreeSet<_>>(), names(&doc));
    let p = s.run(&[], "test", &["--clang", &clang(), "--run-ignored", "only"], &source, "suite"); p.code(0); p.has("1 tests run: 1 passed, 0 failed"); p.has("Alpha.t-ignored");
}
#[test]
fn test_isolation_should_fail_failures_junit_and_json_reports() {
    let s = Suite::new(); let source = s.source("Isolation.cinch", &s.with_test_library(&s.fixture("builtin_test_runner_tests", "Isolation")));
    let junit = s.path("junit.xml"); let json = s.path("report.json");
    let p = s.run(&[], "test", &["--clang", &clang(), "-j", "3", "--junit", junit.to_str().unwrap(), "--json-report", json.to_str().unwrap()], &source, "iso"); p.code(1);
    for message in ["5 tests run: 2 passed, 3 failed, 1 skipped", "boom-result-reason", "FAIL [arith]: expected 3, got 2", "expected failure, but test exited 0"] { p.has(message); }
    // Inspect the emitted root element, not arbitrary attributes in nested testcases.
    let xml = fs::read_to_string(junit).unwrap(); let start = xml.find("<testsuite ").expect("JUnit testsuite root"); let end = start + xml[start..].find('>').unwrap(); let root = &xml[start..end];
    for attribute in ["tests=\"6\"", "failures=\"3\"", "skipped=\"1\""] { assert!(root.contains(attribute), "{xml}"); }
    let report = s.report("report.json"); let summary = field(&report, "summary"); for (key, expected) in [("run", 5), ("passed", 2), ("failed", 3), ("skipped", 1)] { assert_eq!(summary.get_i64(key), Some(expected)); }
}
#[test]
fn test_timeout_and_flaky_retries() {
    let s = Suite::new(); let source = s.source("Timing.cinch", &s.fixture("builtin_test_runner_tests", "Timing").replace("{{path}}", s.path("attempts.txt").to_str().unwrap()));
    // Positional filters follow the source; raw invocation preserves that CLI contract.
    let invoke = |name: &str, prefix: &str| s.raw(&["test", "--clang", &clang(), s.runtime.to_str().unwrap(), s.path(prefix).to_str().unwrap(), source.to_str().unwrap(), name]);
    let p = invoke("test-flaky", "timing"); p.code(0); for m in ["FLAKY", "(try 2/3)", "1 passed (1 flaky)"] { p.has(m); }
    let start = Instant::now(); let p = invoke("test-hang", "timing_to"); p.code(1); p.has("TIMEOUT"); p.has("1 timed out"); assert!(start.elapsed() < Duration::from_secs(15), "timed-out test did not terminate promptly");
}
#[test]
fn test_release_elimination_and_test_boundary_enforcement() {
    let s = Suite::new(); let bad = s.source("BadBoundary.cinch", &s.fixture("builtin_test_runner_tests", "BadBoundary"));
    let p = s.run(&[], "build", &["--clang", &clang()], &bad, "bad_build"); assert_ne!(p.code, 0); assert!(s.diagnostics("bad_build", &p).contains("cannot reference test-only definition"));
    let source = s.source("ProdApp.cinch", &s.fixture("builtin_test_runner_tests", "ProdApp"));
    let p = s.run(&["--release"], "build", &["--clang", &clang()], &source, "prod_release"); p.code(0);
    let ir = fs::read_to_string(s.path("prod_release.ll")).unwrap(); let executable = fs::read(s.path("prod_release.exe")).unwrap();
    for forbidden in ["SENTINEL_TEST_ONLY_SECRET_9911", "SENTINEL_CFG_TEST_SECRET_7733", "SENTINEL_TEST_CASE_SECRET_8822", "test-compute-works", "test-only-sentinel-helper", "cfg-test-sentinel-helper"] { assert!(!ir.contains(forbidden), "{forbidden} survived release IR"); assert!(!executable.windows(forbidden.len()).any(|w| w == forbidden.as_bytes()), "{forbidden} survived release executable"); }
    run(&mut Command::new(s.path("prod_release.exe")), s.temp.path(), Duration::from_secs(30)).code(0);
    let p = s.run(&[], "test", &["--clang", &clang()], &source, "prod_test"); p.code(0); p.has("1 tests run: 1 passed, 0 failed"); p.has("ProdApp.test-compute-works");
}
#[test]
fn test_help_and_fail_fast() {
    let s = Suite::new(); let p = s.raw(&["test", "--help"]); p.code(0); for m in ["Usage:", "--filter-expr", "--junit"] { p.has(m); }
    let source = s.source("FailFast.cinch", &s.fixture("builtin_test_runner_tests", "FailFast"));
    let p = s.run(&[], "test", &["--clang", &clang(), "-j", "1", "--fail-fast"], &source, "ff"); p.code(1); p.has("FailFast.a-first-fail"); p.has("1 tests run: 0 passed, 1 failed"); p.lacks("FailFast.b-second-never-runs"); p.lacks("FailFast.c-third-never-runs");
}
