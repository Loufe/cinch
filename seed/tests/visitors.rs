//! Recursive visitor identity at a separately compiled library boundary.
mod common;

use common::cinch_corpus::{project_files, source};
use common::source_frontend::run_project_files_with_ir;

use sha2::{Digest, Sha256};
use std::{env, fs, path::Path, process::Command};

#[test]
fn postorder_edit_and_changed_edge() {
    let files = project_files("visitors", source("visitors", "client"));
    let (exit, output, _) = run_project_files_with_ir(&files).unwrap();
    assert_eq!((exit, output.as_str()), (0, "12+34++"));
}

fn checked(command: &mut Command) -> std::process::Output {
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{command:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn check_workers(ir: &str, descent: &str, varying: &str) {
    let mut stable = 0;
    let mut changed_edge = false;
    for function in ir.split("\ndefine ").skip(1) {
        let (header, rest) = function.split_once('\n').unwrap();
        let body = rest.split_once("\n}").unwrap().0;
        let name = header.split_once('@').unwrap().1.split_once('(').unwrap().0;
        if header.contains(descent) {
            assert_eq!(header.matches("i64 %").count(), 2, "{header}");
            assert_eq!(body.matches(name).count(), 2, "{header}");
            assert!(!body.contains("@__apply"), "{header}");
            stable += 1;
        }
        if header.contains(varying) && body.matches(name).count() == 1 {
            // The left call may recurse directly. The right must carry
            // the selected visitor to a different worker.
            changed_edge |= body.lines().any(|line| {
                line.contains("call ") && line.contains(varying) && !line.contains(name)
            });
        }
    }
    assert_eq!(stable, 3);
    assert!(changed_edge, "missing changing-child fallback");
}

// Exercise the object CLI directly as well as the project driver above.
// Remove the dependency source before asking the release client to specialize.
#[test]
fn packed_visitor_workers() {
    let Some(frontend) = common::external_frontend::configured().unwrap() else {
        return;
    };
    let objects = env::var_os("CINCH_TEST_OBJECTS").unwrap();
    let base: serde_json::Value = serde_json::from_slice(&fs::read(&objects).unwrap()).unwrap();
    for (module, descent, varying) in [
        ("grove", "descend", "vary"),
        ("orchard", "survey", "switching"),
    ] {
        let provider = source("visitors", "grove")
            .replace("descend", descent)
            .replace("vary", varying)
            .replace("visit", if module == "grove" { "visit" } else { "action" });
        let file = format!("fixture/{module}.cinch");
        let dir = common::project("visitors", &[(&file, &provider)]);
        let compile = |mode: &str| {
            let mut command = Command::new(&frontend.compiler);
            command
                .current_dir(&dir)
                .args([mode, "--release", "--interfaces"])
                .env("CINCH_RC_DEBUG", "0")
                .env("CINCH_HEAP_LIMIT", "256M");
            command
        };
        checked(
            compile("--emit-object")
                .arg(&frontend.interfaces)
                .arg("--objects")
                .arg(&objects)
                .args([&file, "tree.ll", "tree.o", "tree.cpk"]),
        );
        fs::remove_file(dir.join(file)).unwrap();
        let object = dir.join("tree.o");
        let metadata = dir.join("tree.cpk");
        let digest = |file: &Path| format!("{:x}", Sha256::digest(fs::read(file).unwrap()));
        let config = serde_json::json!({
            "schema": 1, "target": base["target"],
            "object": object, "object_sha256": digest(&object),
            "metadata": metadata, "metadata_sha256": digest(&metadata)
        });
        fs::write(dir.join("objects.json"), config.to_string()).unwrap();
        let client = source("visitors", "client")
            .replace("grove", module)
            .replace("descend", descent)
            .replace("vary", varying);
        fs::write(dir.join("Main.cinch"), client).unwrap();
        checked(compile("--emit-ir").args([
            "tree.cpk",
            "--objects",
            "objects.json",
            "Main.cinch",
            "client.ll",
        ]));
        check_workers(
            &fs::read_to_string(dir.join("client.ll")).unwrap(),
            descent,
            varying,
        );
        let mut link = Command::new(env::var_os("CINCH_CLANG").unwrap_or_else(|| "clang".into()));
        link.current_dir(&dir)
            .args(["-O2", "client.ll", "tree.o"])
            .arg(env::var_os("CINCH_TEST_RUNTIME_ARCHIVE").unwrap())
            .args(["-o", "client"]);
        if cfg!(target_os = "linux") {
            link.args(["-ldl", "-lpthread", "-lm"]);
        }
        checked(&mut link);
        let output = checked(
            Command::new(dir.join("client"))
                .env("CINCH_RC_DEBUG", "1")
                .env("CINCH_LEAK_CHECK", "1")
                .env("CINCH_ALLOC_STATS", "1"),
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("leaked=0"), "{stderr}");
        assert_eq!(output.stdout, b"12+34++");
        common::cleanup(&dir);
    }
}
