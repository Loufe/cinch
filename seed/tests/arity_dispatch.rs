//! Exact arity inside an open callback set.
mod common;

use common::cinch_corpus::{project_files, source};
use sha2::{Digest, Sha256};
use std::{env, fs, path::Path, process::Command};

fn checked(command: &mut Command) -> std::process::Output {
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{command:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn run(case: &str, renamed: bool, output: &[u8]) -> (String, usize) {
    let files = project_files("arity_dispatch", source("arity_dispatch", case));
    let inputs: Vec<_> = files
        .iter()
        .map(|(name, text)| {
            let code = if renamed {
                text.replace("binary", "append-digit")
                    .replace("factory", "make-step")
                    .replace("through", "invoke")
                    .replace("trial", "evaluate")
            } else {
                text.to_string()
            };
            (*name, code)
        })
        .collect();
    let refs: Vec<_> = inputs.iter().map(|(p, s)| (*p, s.as_str())).collect();
    let dir = common::project("arity_dispatch", &refs);
    let exe = dir.join("program");
    if let Some(frontend) = common::external_frontend::configured().unwrap() {
        // A project build may propagate the provider's callback back into
        // the client. Seal the provider first to keep its argument opaque.
        let objects = env::var_os("CINCH_TEST_OBJECTS").unwrap();
        let base: serde_json::Value = serde_json::from_slice(&fs::read(&objects).unwrap()).unwrap();
        let file = "fixture/bridge.cinch";
        let compile = |mode: &str| {
            let mut command = Command::new(&frontend.compiler);
            command
                .current_dir(&dir)
                .args([mode, "--interfaces"])
                .env("CINCH_RC_DEBUG", "0")
                .env("CINCH_HEAP_LIMIT", "512M");
            command
        };
        checked(
            compile("--emit-object")
                .arg(&frontend.interfaces)
                .arg("--objects")
                .arg(&objects)
                .args([file, "provider.ll", "provider.o", "provider.cpk"]),
        );
        fs::remove_file(dir.join(file)).unwrap();
        let object = dir.join("provider.o");
        let metadata = dir.join("provider.cpk");
        let digest = |file: &Path| format!("{:x}", Sha256::digest(fs::read(file).unwrap()));
        let config = serde_json::json!({
            "schema": 1, "target": base["target"],
            "object": object, "object_sha256": digest(&object),
            "metadata": metadata, "metadata_sha256": digest(&metadata)
        });
        fs::write(dir.join("objects.json"), config.to_string()).unwrap();
        checked(compile("--emit-ir").args([
            "provider.cpk",
            "--objects",
            "objects.json",
            "Main.cinch",
            "program.ll",
        ]));
        let mut link = Command::new(env::var_os("CINCH_CLANG").unwrap_or_else(|| "clang".into()));
        link.current_dir(&dir)
            .args(["-O2", "program.ll", "provider.o"])
            .arg(env::var_os("CINCH_TEST_RUNTIME_ARCHIVE").unwrap())
            .args(["-o", "program"]);
        if cfg!(target_os = "linux") {
            link.args(["-ldl", "-lpthread", "-lm"]);
        }
        checked(&mut link);
    } else {
        let profile = cinch::core::TargetProfile::native();
        assert_eq!(
            common::build_executable_with_profile(&dir, "Main.cinch", &exe, &profile).unwrap(),
            0
        );
    }
    let out = Command::new(&exe)
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_RC_DEBUG", "1")
        .env("CINCH_ALLOC_STATS", "1")
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success() && log.contains("leaked=0"),
        "{case}: {log}"
    );
    assert_eq!(out.stdout, output, "{case}");
    let count = log
        .split_once("header-blocks=")
        .unwrap()
        .1
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let ir = std::fs::read_to_string(exe.with_extension("ll")).unwrap();
    common::cleanup(&dir);
    (ir, count)
}

fn worker<'a>(ir: &'a str, name: &str) -> &'a str {
    ir.split("\ndefine ")
        .skip(1)
        .find(|body| body.lines().next().unwrap().contains(name))
        .unwrap_or_else(|| panic!("missing {name}"))
        .split_once("\n}")
        .unwrap()
        .0
}

#[test]
fn guarded_binary() {
    for renamed in [false, true] {
        let (actual, blocks) = run("dispatch", renamed, b"abcabc");
        let (manual, expected) = run("manual", renamed, b"abcabc");
        eprintln!("renamed={renamed} blocks={blocks} manual={expected}");
        if common::external_frontend::configured().unwrap().is_none() {
            continue;
        }
        let name = if renamed { ".evaluate\"" } else { ".trial\"" };
        let body = worker(&actual, name);
        let reference = worker(&manual, name);
        assert!(body.contains("%cloeq") && body.contains("%clonf"), "{body}");
        assert_eq!(body.matches("@__apply").count(), 1, "{body}");
        assert_eq!(reference.matches("@__apply").count(), 1, "{reference}");
        let guard = body.split_once("%clob").unwrap().1;
        let miss_label = guard
            .lines()
            .find(|line| line.contains("br i1"))
            .unwrap()
            .rsplit_once("label %")
            .unwrap()
            .1
            .split(',')
            .next()
            .unwrap();
        let (hit, miss) = body.split_once(&format!("\n{miss_label}:")).unwrap();
        let entry = if renamed {
            ".append$2ddigit"
        } else {
            ".binary"
        };
        assert!(
            hit.lines().any(|line| {
                (line.contains("call i64") || line.contains("call fastcc i64"))
                    && line.contains(entry)
            }) || hit.contains("@cinch_nat_mul"),
            "{hit}"
        );
        assert!(!hit.contains("%argv") && !hit.contains("@__apply"), "{hit}");
        assert!(miss.contains("@__apply"), "{miss}");
        assert_eq!(blocks, expected);
    }
}
