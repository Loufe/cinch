mod common;

use common::cinch_corpus::{project_files, source};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

#[test]
fn scope() {
    let entry = source("transition_relation", "scope");
    let files = project_files("transition_relation", entry);
    let prefix = if common::external_frontend::configured().unwrap().is_none() {
        ""
    } else {
        "cinch.typed.m."
    };
    for name in ["scoped", "framed"] {
        let renamed: Vec<_> = files
            .iter()
            .map(|(path, src)| {
                let text = if name == "scoped" {
                    src.to_string()
                } else {
                    src.replace("scoped", name)
                        .replace("Read", "Lookup")
                        .replace("read-value", "request")
                        .replace("step", "visit")
                        .replace("shift", "adjust")
                };
                (*path, text)
            })
            .collect();
        let refs: Vec<_> = renamed
            .iter()
            .map(|(path, text)| (*path, text.as_str()))
            .collect();
        let (exit, out, ir) = common::source_frontend::run_project_files_with_ir(&refs).unwrap();
        assert_eq!((exit, out.as_str()), (0, ""));
        let mut checker = Command::new("python3")
            .arg("-B")
            .arg(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../tooling/check_handler_transition.py"),
            )
            .arg(format!("{prefix}Main.{name}"))
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        checker
            .stdin
            .take()
            .unwrap()
            .write_all(ir.as_bytes())
            .unwrap();
        assert!(checker.wait().unwrap().success());
    }
}
