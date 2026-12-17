//! Behavioral CLI port of test_builtin_bench_runner.py.
#[path = "support/builtin_cli.rs"] mod support;
use support::*;
use std::fs;
#[test]
fn test_help_flag() { let s = Suite::new(); let p = s.raw(&["bench", "--help"]); p.code(0); for m in ["cinch bench", "--save-baseline", "--html-report"] { p.has(m); } }
#[test]
fn test_direct_bencher_criterion_group_reports_and_leak_check() {
    let s = Suite::new(); let source = s.source("FibBench.cinch", &s.fixture("builtin_bench_runner_tests", "FibBench"));
    let p = s.run(&[], "bench", &["--list-json"], &source, "fib"); p.code(0); let doc = p.json(); assert_eq!(doc.get_i64("count"), Some(5));
    let by_name = |name| rows(&doc, "benchmarks").iter().find(|r| r.get_str("name") == Some(name)).unwrap();
    assert_eq!(by_name("FibBench.bench-direct").get_str("kind"), Some("direct")); assert_eq!(by_name("FibBench.bench-direct").get_str("group"), Some("fib")); assert_eq!(by_name("FibBench.bench-with-bencher").get_str("kind"), Some("bencher")); assert_eq!(by_name("FibBench.bench-criterion-group").get_str("kind"), Some("criterion-group")); assert_eq!(by_name("FibBench.bench-ignored").get_bool("ignored"), Some(true));
    let p = s.run(&[], "bench", &["--list", "-E", "group(fib) and not tag(bencher)"], &source, "fib"); p.code(0); p.has("FibBench.bench-direct"); p.lacks("FibBench.bench-with-bencher");
    let json = s.path("report.json"); let csv = s.path("report.csv"); let html = s.path("report.html");
    let p = s.run(&[], "bench", &["--clang", &clang(), "--quick", "--warm-up-time", "30", "--measurement-time", "80", "--sample-size", "12", "--nresamples", "80", "--leak-check", "--json-report", json.to_str().unwrap(), "--csv-report", csv.to_str().unwrap(), "--html-report", html.to_str().unwrap()], &source, "fib"); p.code(0);
    for m in ["5 benchmarks measured", "1 skipped", "fib/FibBench.bench-direct", "scaling/fib/10", "scaling/fib/20", "thrpt:", "R^2"] { p.has(m); }
    let report = s.report("report.json"); assert_eq!(report.get_i64("schema"), Some(1)); assert_eq!(field(&report, "summary").get_i64("benchmarks"), Some(5)); assert_eq!(field(&report, "summary").get_i64("skipped"), Some(1));
    let benchmarks = rows(&report, "benchmarks"); for name in ["fib/FibBench.bench-direct", "scaling/fib/10", "scaling/fib/20"] { assert!(benchmarks.iter().any(|b| b.get_str("name") == Some(name))); }
    for b in benchmarks { assert!(b.get_i64("samples").unwrap() >= 12); assert!(b.get_i64("total_iterations").unwrap() > 0); let median = field(b, "median"); assert!(number(field(median, "lower_ns")) <= number(field(median, "upper_ns"))); }
    // Fixture names contain no CSV delimiters; all records must still have the header's width.
    let csv = fs::read_to_string(csv).unwrap(); let mut lines = csv.lines(); let header: Vec<_> = lines.next().unwrap().split(',').collect(); assert!(header.contains(&"median_ns")); assert!(header.contains(&"r_squared")); let records: Vec<_> = lines.filter(|line| !line.is_empty()).collect(); assert_eq!(records.len(), 5); for line in records { assert_eq!(line.split(',').count(), header.len(), "{line}"); }
    let html = fs::read_to_string(html).unwrap(); for m in ["Cinch Criterion Benchmark Report", "<svg", "scaling/fib/20"] { assert!(html.contains(m)); }
}
#[test]
fn test_baseline_save_compare_and_fail_on_regression() {
    let s = Suite::new(); let template = s.fixture("builtin_bench_runner_tests", "RegBench");
    let workload = |iterations: &str| template.replace("{{iterations}}", iterations);
    let source = s.source("RegBench.cinch", &workload("2000")); let baseline = s.path("baselines");
    let invoke = |mode: &[&str]| { let mut args = vec!["--clang".into(), clang(), "--quick".into(), "--warm-up-time".into(), "20".into(), "--measurement-time".into(), "60".into(), "--sample-size".into(), "15".into(), "--nresamples".into(), "80".into(), "--baseline-dir".into(), baseline.to_str().unwrap().into()]; args.extend(mode.iter().map(|s| s.to_string())); s.run(&[], "bench", &args.iter().map(String::as_str).collect::<Vec<_>>(), &source, "reg") };
    invoke(&["--save-baseline", "main"]).code(0); assert!(baseline.join("main.json").is_file());
    fs::write(&source, workload("60000")).unwrap(); let p = invoke(&["--baseline", "main", "--fail-on-regression"]); p.code(3); p.has("Performance has regressed");
}
#[test]
fn test_release_elimination_and_bench_boundary() {
    let s = Suite::new(); let source = s.source("Prod.cinch", &s.fixture("builtin_bench_runner_tests", "Prod"));
    let ir = s.path("prod.ll"); let p = s.raw(&["--release", "--emit-ir-only", source.to_str().unwrap(), ir.to_str().unwrap()]); p.code(0); let ir = fs::read_to_string(ir).unwrap(); for forbidden in ["BENCH_ONLY_SECRET_SHOULD_NOT_SURVIVE", "bench-helper", "bench-add"] { assert!(!ir.contains(forbidden)); }
    let bad = s.source("BadProd.cinch", &s.fixture("builtin_bench_runner_tests", "BadProd")); let p = s.run(&[], "build", &["--clang", &clang()], &bad, "bad_build"); assert_ne!(p.code, 0); assert!(s.diagnostics("bad_build", &p).contains("bench-only"));
}
