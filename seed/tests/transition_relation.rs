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

#[test]
fn in_compiler_verify_codegen_validates_and_rejects_tampered_handler_transitions() {
    let Some(frontend) = common::external_frontend::configured().unwrap() else {
        return;
    };
    let entry = source("transition_relation", "scope_tv");
    let files = project_files("transition_relation", entry);
    let (exit, out, ir) = common::source_frontend::run_project_files_with_ir(&files).unwrap();
    assert_eq!((exit, out.as_str()), (0, ""));

    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("cinch-tr-tv-{}-{stamp}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut bundle = String::new();
    for (rel, content) in &files {
        bundle.push_str(&format!("-- source: {rel}\n{content}\n\n"));
    }
    let main_path = dir.join("Main.cinch");
    std::fs::write(&main_path, &bundle).unwrap();
    let good_ll = dir.join("good.ll");
    std::fs::write(&good_ll, &ir).unwrap();

    let run_tv = |ll_path: &Path| {
        let out = Command::new(&frontend.compiler)
            .arg("--interfaces")
            .arg(&frontend.interfaces)
            .arg("verify-codegen")
            .arg(&main_path)
            .arg("--module=Main")
            .arg(format!("--llvm={}", ll_path.display()))
            .output()
            .expect("invoke stage3 verify-codegen");
        let text = format!(
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        (out.status.success(), text)
    };

    let (ok, text) = run_tv(&good_ll);
    assert!(
        ok && text.contains("[VERIFIED] Main.scoped (handler-transition)"),
        "expected in-compiler handler-transition verification:\n{text}"
    );

    let scoped_hdr = "define i64 @\"cinch.typed.m.Main.scoped\"";
    let scoped_start = ir.find(scoped_hdr).expect("expected Main.scoped define in Stage 3 IR");

    // Tamper 1: duplicate handler frame drop inside Main.scoped -> rejected as dead or unknown frame.
    let drop_needle = "call void @cinch.typed.rc.drop(i64 ";
    let pos = ir[scoped_start..]
        .find(drop_needle)
        .expect("expected handler frame drop in Main.scoped")
        + scoped_start;
    let line_end = ir[pos..].find('\n').unwrap() + pos;
    let drop_line = &ir[pos..line_end];
    let bad_drop_ir = format!("{}\n  {}{}", &ir[..line_end], drop_line.trim(), &ir[line_end..]);
    let bad_drop_ll = dir.join("bad_drop.ll");
    std::fs::write(&bad_drop_ll, &bad_drop_ir).unwrap();
    let (ok_drop, text_drop) = run_tv(&bad_drop_ll);
    assert!(
        !ok_drop
            && text_drop.contains("[DISPROVED] Main.scoped (handler-transition)")
            && text_drop.contains("dead or unknown frame"),
        "expected double-drop rejection:\n{text_drop}"
    );

    // Tamper 2: cyclic handler boundary inside Main.scoped -> rejected fail-closed.
    let bad_cycle_ir = format!(
        "{}{}",
        &ir[..scoped_start],
        ir[scoped_start..].replacen(
            "ret i64 ",
            "br label %tr_cycle\ntr_cycle:\n  br label %tr_cycle\ntr_dead:\n  ret i64 ",
            1,
        )
    );
    let bad_cycle_ll = dir.join("bad_cycle.ll");
    std::fs::write(&bad_cycle_ll, &bad_cycle_ir).unwrap();
    let (ok_cycle, text_cycle) = run_tv(&bad_cycle_ll);
    assert!(
        !ok_cycle
            && text_cycle.contains("[DISPROVED] Main.scoped (handler-transition)")
            && text_cycle.contains("cyclic handler boundary"),
        "expected cyclic boundary rejection:\n{text_cycle}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
