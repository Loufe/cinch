//! File-driven integration tests for `cinch codemod` and `cinch refactor`.
//!
//! All Cinch programs, rules, plugin modules, manifests, and expected trees
//! live under `tooling/tests/fixtures/<suite>/<case>/`. This Rust harness only
//! copies `input/` to a temp directory, runs the Stage 3 compiler, and diffs
//! files against `expected/` or the input snapshot. No Cinch source text is
//! embedded here.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    env::var_os("CINCH_TEST_ROOT")
        .map(PathBuf::from)
        .expect("run through tooling/tests/run_stage3_codemod.sh or run_stage3_library.sh")
}

fn compiler() -> PathBuf {
    if let Some(path) = env::var_os("CINCH_TEST_COMPILER") {
        return PathBuf::from(path);
    }
    let path = repo_root().join("build/modules/cinch");
    assert!(
        path.is_file(),
        "Stage 3 compiler missing at {}; run tooling/module-build.sh --fixpoint first",
        path.display()
    );
    path
}

fn suite_dir() -> PathBuf {
    let suite = env::var("CODEMOD_FIXTURES").unwrap_or_else(|_| "codemod".into());
    repo_root().join("tooling/tests/fixtures").join(suite)
}

fn copy_tree(from: &Path, to: &Path) {
    for entry in fs::read_dir(from).unwrap_or_else(|e| panic!("read {}: {e}", from.display())) {
        let entry = entry.unwrap();
        let src = entry.path();
        let dst = to.join(entry.file_name());
        if src.is_dir() {
            fs::create_dir_all(&dst).unwrap();
            copy_tree(&src, &dst);
        } else {
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent).unwrap();
            }
            fs::copy(&src, &dst).unwrap();
        }
    }
}

fn collect_files(root: &Path, prefix: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
    if !root.exists() {
        return;
    }
    for entry in fs::read_dir(root).unwrap_or_else(|e| panic!("read {}: {e}", root.display())) {
        let entry = entry.unwrap();
        let path = entry.path();
        let rel = path.strip_prefix(prefix).unwrap_or(&path).to_path_buf();
        if path.is_dir() {
            collect_files(&path, prefix, out);
        } else {
            out.insert(rel.to_string_lossy().into_owned(), fs::read(&path).unwrap());
        }
    }
}

fn parse_case(text: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in text.lines() {
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        let (key, value) = line.split_once('=').expect("case line key=value");
        map.insert(key.trim().to_string(), value.trim().to_string());
    }
    map
}

fn run_case(case_dir: &Path) {
    let name = case_dir.file_name().unwrap().to_string_lossy();
    let meta_path = case_dir.join("case.txt");
    let meta = parse_case(&fs::read_to_string(&meta_path).expect("read case.txt"));
    let args_text = meta.get("args").expect("case.txt needs args");
    let expected_exit: i32 = meta
        .get("exit")
        .map(|s| s.parse().expect("integer exit"))
        .unwrap_or(0);
    let unchanged = meta.get("expect_unchanged").is_some_and(|v| v == "true");
    let stdout_needle = meta.get("stdout_contains").cloned();
    let stderr_needle = meta.get("stderr_contains").cloned();

    let temp = env::temp_dir().join(format!(
        "cinch-codemod-it-{}-{name}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&temp);
    fs::create_dir_all(&temp).unwrap();
    copy_tree(&case_dir.join("input"), &temp);
    let mut before = BTreeMap::new();
    collect_files(&temp, &temp, &mut before);

    let root = temp.to_string_lossy().into_owned();
    let args: Vec<String> = args_text
        .split_whitespace()
        .map(|a| a.replace("{ROOT}", &root))
        .collect();
    let output = Command::new(compiler())
        .current_dir(&temp)
        .env("CINCH_LEAK_CHECK", "1")
        .args(&args)
        .output()
        .unwrap_or_else(|e| panic!("run compiler for {name}: {e}"));
    let code = output.status.code().expect("compiler terminated by signal");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(
        code, expected_exit,
        "{name}: exit code mismatch\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );
    if let Some(needle) = stdout_needle {
        assert!(stdout.contains(&needle), "{name}: stdout missing {needle:?}: {stdout}");
    }
    if let Some(needle) = stderr_needle {
        assert!(stderr.contains(&needle), "{name}: stderr missing {needle:?}: {stderr}");
    }

    let mut after = BTreeMap::new();
    collect_files(&temp, &temp, &mut after);
    if unchanged {
        assert_eq!(before, after, "{name}: files changed on failed/dry-run case");
    }
    let expected_dir = case_dir.join("expected");
    if expected_dir.exists() {
        let mut expected = BTreeMap::new();
        collect_files(&expected_dir, &expected_dir, &mut expected);
        for (rel, bytes) in &expected {
            let got = after
                .get(rel)
                .unwrap_or_else(|| panic!("{name}: missing expected file {rel}"));
            assert_eq!(
                String::from_utf8_lossy(got),
                String::from_utf8_lossy(bytes),
                "{name}: file mismatch {rel}"
            );
        }
    }
    let _ = fs::remove_dir_all(&temp);
}

#[test]
fn stage3_codemod_fixtures() {
    let suite = suite_dir();
    assert!(suite.is_dir(), "missing fixture suite {}", suite.display());
    let mut cases: Vec<PathBuf> = fs::read_dir(&suite)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect();
    cases.sort();
    assert!(!cases.is_empty(), "no fixture cases in {}", suite.display());
    for case in cases {
        run_case(&case);
    }
}
