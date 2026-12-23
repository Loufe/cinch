//! Core output (`design/core-output.md`): the golden corpus regenerates byte
//! for byte, the frontend stages stay target independent, the verifier
//! rejects what it must, `diff` reports the documented path, and a build's
//! manifest records the dump it wrote.
//!
//! The golden files are produced by the same composition the compiler uses
//! ([`cinch::coretext::dump`] with the checked interfaces, the entry modules
//! and specialization's rewrite applications). Set `CINCH_UPDATE_CORE=1` to
//! rewrite them after an intended format change; the default run only reads.

mod common;

use cinch::core::TargetProfile;
use cinch::coretext::{self, Stage};
use cinch::driver::{check_sources_ifaces, check_sources_profile_ifaces};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Keep serialized fixture bytes independent of the machine running the tests.
/// Core emission checks this target without linking or executing foreign code.
const GOLDEN_TARGET: &str = "aarch64-apple-darwin";

fn core_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/core")
}

/// The stage each golden file is dumped at: the stage that makes its feature
/// explicit. A feature the checked program already carries is dumped at
/// `checked`, so the file also shows the frontend's own answers.
fn golden_stage(name: &str) -> Stage {
    match name {
        "dictionaries" | "evidence" | "indices" => Stage::Checked,
        _ => Stage::Lowered,
    }
}

/// Print one corpus file the way the installed command does.
///
/// `core emit` is the pipeline the build runs, including specialization,
/// dead-unit pruning, reference counting, frame allocation and the rewrite
/// annotations, so a golden produced any other way is a second definition
/// of the lowered stage. The entry is copied into `scratch` because the
/// command writes beside it.
fn dump_via_command(scratch: &Path, name: &str, src: &Path, stage: Stage) -> String {
    let work = scratch.join(name);
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).expect("corpus scratch");
    let entry = work.join(format!("{name}.cinch"));
    std::fs::copy(src, &entry).expect("copy corpus source");
    let out = work.join(format!("{name}.core"));
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_cinch"));
    match stage {
        Stage::Checked => {
            command.arg("check").arg("--dump-core=checked").arg(&entry);
        }
        _ => {
            command.arg("emit-ir").arg("--dump-core=lowered");
            // The corpus pins the case-of-case rule on one fixture; every
            // other golden runs the shipped defaults.
            if name.starts_with("joins") {
                command.arg("--case-of-case");
            }
            command.arg("-o").arg(work.join(format!("{name}.ll"))).arg(&entry);
        }
    }
    let output = command.output().expect("run seed dump-core");
    assert!(
        output.status.success(),
        "{name}: dump-core failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let dumped = match stage {
        Stage::Checked => work.join(format!("build/{name}.checked.core")),
        _ => work.join(format!("build/{name}.core")),
    };
    let text = std::fs::read_to_string(&dumped).expect("emitted corpus dump");
    let _ = std::fs::write(&out, &text);
    text
}

#[test]
fn golden_files_regenerate_byte_for_byte() {
    // The golden is the command line's output, not an approximation of it:
    // `core emit` owns the pipeline (specialization, pruning, counting,
    // frame allocation and the rewrite annotations), and this test drives
    // that command so the corpus and `core_emit_writes_the_golden_file`
    // cannot diverge again.
    let update = std::env::var_os("CINCH_UPDATE_CORE").is_some();
    let dir = core_dir();
    let scratch = std::env::temp_dir().join(format!("cinch_core_golden_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).expect("scratch dir");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .expect("tests/core")
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            if path.extension().map(|ext| ext == "cinch").unwrap_or(false) {
                Some(path.file_stem()?.to_string_lossy().to_string())
            } else {
                None
            }
        })
        .collect();
    names.sort();
    assert!(
        names.len() >= 7,
        "the corpus covers dictionaries, evidence, indices, ownership, rewrites, prims and quotes"
    );
    for name in names {
        let src = dir.join(format!("{name}.cinch"));
        let stage = golden_stage(&name);
        let text = dump_via_command(&scratch, &name, &src, stage);
        // The printer is deterministic: the same program prints the same
        // bytes, so a golden file is a fixed point rather than a sample.
        let again = dump_via_command(&scratch, &name, &src, stage);
        assert_eq!(text, again, "{name}: printing twice changed the text");
        // Every golden file verifies: the reader checks the printed grammar.
        if let Err(errors) = coretext::verify(&text) {
            let rows: Vec<String> = errors.iter().map(|error| error.to_string()).collect();
            panic!("{name}: the dump does not verify:\n{}", rows.join("\n"));
        }
        let out_path = dir.join(format!("{name}.core"));
        if update {
            std::fs::write(&out_path, &text).expect("write golden");
        } else {
            let expected = std::fs::read_to_string(&out_path).unwrap_or_else(|e| {
                panic!(
                    "{name}: cannot read {}: {e}; run with CINCH_UPDATE_CORE=1",
                    out_path.display()
                )
            });
            assert_eq!(
                text,
                expected,
                "{name}: the dump moved; run with CINCH_UPDATE_CORE=1 to accept it"
            );
        }
    }
}

#[test]
fn checked_and_owned_are_target_independent() {
    let src = common::cinch_corpus::source("core_output", "checked_and_owned_are_target_independent");
    let triples = [
        "aarch64-apple-darwin",
        "x86_64-apple-darwin",
        "x86_64-unknown-linux-gnu",
    ];
    let mut checked: Vec<String> = Vec::new();
    let mut owned: Vec<String> = Vec::new();
    let mut lowered: Vec<String> = Vec::new();
    for triple in triples {
        let profile = profile_of(triple);
        let text = std::thread::Builder::new()
            .stack_size(128 * 1024 * 1024)
            .spawn({
                let src = src.to_string();
                let profile = profile.clone();
                move || {
                    let (program, ifaces) =
                        check_sources_profile_ifaces(&src, "targets.cinch", &profile)
                            .unwrap_or_else(|e| panic!("{triple}: check failed: {e}"));
                    let modules: BTreeSet<String> = ["Main".to_string()].into_iter().collect();
                    let checked = coretext::dump(
                        &program,
                        Stage::Checked,
                        &profile,
                        &ifaces,
                        &modules,
                        &BTreeMap::new(),
                        0,
                    );
                    let counts = cinch::rc::insert(program.clone(), &profile).expect("rc");
                    let owned = coretext::dump(
                        &counts,
                        Stage::Owned,
                        &profile,
                        &ifaces,
                        &modules,
                        &BTreeMap::new(),
                        0,
                    );
                    let (specialized, _) =
                        cinch::specialize::optimize(&program, &profile).expect("specialize");
                    let lowered = cinch::rc::insert_closed(specialized, &profile).expect("rc");
                    let lowered = coretext::dump(
                        &lowered,
                        Stage::Lowered,
                        &profile,
                        &ifaces,
                        &modules,
                        &BTreeMap::new(),
                        0,
                    );
                    (checked, owned, lowered)
                }
            })
            .expect("spawn")
            .join()
            .expect("target thread");
        checked.push(text.0);
        owned.push(text.1);
        lowered.push(text.2);
    }
    for (index, triple) in triples.iter().enumerate().skip(1) {
        assert_eq!(
            checked[0], checked[index],
            "checked Core differs for {triple}: a target fact leaked into the frontend"
        );
        assert_eq!(
            owned[0], owned[index],
            "owned Core differs for {triple}: a target fact leaked into the frontend"
        );
    }
    assert!(
        !checked[0].contains("target "),
        "the checked stage prints no target line"
    );
    assert!(
        !owned[0].contains("target "),
        "the owned stage prints no target line"
    );
    // The lowered stage names its target, so at least one triple must differ.
    assert!(
        lowered.iter().any(|text| text != &lowered[0]),
        "the lowered stage prints the target, so the three triples cannot all agree"
    );
}

fn profile_of(triple: &str) -> TargetProfile {
    match triple {
        "aarch64-apple-darwin" => {
            let mut profile = TargetProfile::native();
            profile.name = triple.to_string();
            profile.triple = triple.to_string();
            profile.os = "darwin".to_string();
            profile.arch = "aarch64".to_string();
            profile.libc = "libSystem".to_string();
            profile
        }
        "x86_64-apple-darwin" => {
            let mut profile = TargetProfile::native();
            profile.name = triple.to_string();
            profile.triple = triple.to_string();
            profile.os = "darwin".to_string();
            profile.arch = "x86_64".to_string();
            profile.libc = "libSystem".to_string();
            profile
        }
        _ => {
            let mut profile = TargetProfile::native();
            profile.name = triple.to_string();
            profile.triple = triple.to_string();
            profile.os = "linux".to_string();
            profile.arch = "x86_64".to_string();
            profile.libc = "glibc".to_string();
            profile
        }
    }
}

/// A minimal readable file the verifier tests edit in place.
const BASE: &str = "\
core 1
module Main
source sha256:0000000000000000000000000000000000000000000000000000000000000000
unit Main.small :: Nat -> Nat
  @params t0 :: Nat @owned
  @stage(checked)
  body (local t0)
end
";

fn with_unit(extra: &str) -> String {
    format!("{BASE}{extra}")
}

#[test]
fn verify_accepts_the_hand_written_file() {
    let report = coretext::verify(BASE).expect("the base file verifies");
    assert_eq!(report.units, 1);
    assert_eq!(report.stage.as_deref(), Some("checked"));
    assert_eq!(report.expressions, 1);
    assert_eq!(report.annotations.get("stage"), Some(&1));
}

#[test]
fn quoted_unit_names_resolve_their_declared_module() {
    let valid = BASE.replace("unit Main.small", "unit 'Main.small?'");
    coretext::verify(&valid).expect("a quoted unit still belongs to Main");
    let invalid = valid.replace("unit 'Main.small?'", "unit 'Other.small?'");
    let errors = coretext::verify(&invalid).expect_err("a quoted name cannot hide an undeclared module");
    assert!(errors.iter().any(|e| e.message.contains("not declared")), "{errors:?}");
}

#[test]
fn reuse_kept_marks_accept_only_distinct_existing_slots() {
    let text = BASE.replace("unit Main.small", "global Main.Box\nunit Main.small")
        .replace("body (local t0)",
            "body (release t0 @token(t1) (moved) (rest) (reuse t1 @kept(0) Main.Box (args (int 1))))");
    coretext::verify(&text).expect("a preserved reuse field is a supported printer mark");
    for mark in ["@kept(1)", "@kept(0,0)", "@kept(x)", "@kept()"] {
        let bad = text.replace("@kept(0)", mark);
        let errors = coretext::verify(&bad).expect_err("invalid kept slots must be rejected");
        assert!(errors.iter().any(|e| e.message.contains("@kept")), "{errors:?}");
    }
}

#[test]
fn verify_rejects_an_out_of_scope_local() {
    let text = BASE.replace("body (local t0)", "body (local t7)");
    let errors = coretext::verify(&text).expect_err("an unbound local is refused");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].unit, "Main.small");
    assert_eq!(errors[0].path, "body");
    assert!(errors[0].message.contains("t7"), "{}", errors[0].message);
}

#[test]
fn verify_accepts_a_join_and_its_jumps() {
    // The join's parameter is in scope in its body and not in its
    // continuation, and a jump in an alternative of the decision that is the
    // join's continuation delivers the join's result.
    let text = with_unit(
        "\
unit Main.use :: Nat -> Nat
  @params t0 :: Nat @owned
  @stage(checked)
  body (join j0
    (params (t1 @class(owned)))
    (local t1)
    (case (local t0)
      ((con 0) (jump j0 (int 1)))
      ((con 1 (t2 @class(owned))) (jump j0 (local t2)))))
end
",
    );
    let report = coretext::verify(&text).expect("the join verifies");
    assert_eq!(report.units, 2);
}

#[test]
fn verify_rejects_a_jump_with_no_enclosing_join() {
    let text = with_unit(
        "\
unit Main.use :: Nat -> Nat
  @params t0 :: Nat @owned
  @stage(checked)
  body (jump j0 (local t0))
end
",
    );
    let errors = coretext::verify(&text).expect_err("a jump with no join is refused");
    assert!(
        errors.iter().any(|error| error.message.contains("not in scope")),
        "{errors:?}"
    );
}

#[test]
fn verify_rejects_a_jump_out_of_the_joins_destination() {
    // The jump is in the `let` value, a value position of its own, so its
    // value never reaches the join's continuation.
    let text = with_unit(
        "\
unit Main.use :: Nat -> Nat
  @params t0 :: Nat @owned
  @stage(checked)
  body (join j0
    (params (t1 @class(owned)))
    (local t1)
    (let t2 @class(owned) (jump j0 (local t0)) (local t2)))
end
",
    );
    let errors = coretext::verify(&text).expect_err("a value-position jump is refused");
    assert!(
        errors.iter().any(|error| error.message.contains("not the result of `j0`")),
        "{errors:?}"
    );
}

#[test]
fn verify_rejects_a_jump_with_the_wrong_number_of_arguments() {
    let text = with_unit(
        "\
unit Main.use :: Nat -> Nat
  @params t0 :: Nat @owned
  @stage(checked)
  body (join j0
    (params (t1 @class(owned)))
    (local t1)
    (jump j0))
end
",
    );
    let errors = coretext::verify(&text).expect_err("the argument count is checked");
    assert!(
        errors.iter().any(|error| error.message.contains("parameters")),
        "{errors:?}"
    );
}

#[test]
fn verify_rejects_a_duplicated_unit_name() {
    let text = with_unit(
        "\
unit Main.small :: Nat -> Nat
  @stage(checked)
  body (int 0)
end
",
    );
    let errors = coretext::verify(&text).expect_err("a repeated unit is refused");
    assert!(
        errors.iter().any(|error| error.unit == "Main.small"
            && error.message.contains("not unique")),
        "{errors:?}"
    );
}

#[test]
fn verify_rejects_an_unknown_annotation() {
    let text = BASE.replace("@stage(checked)", "@inlined(yes)");
    let errors = coretext::verify(&text).expect_err("an unknown annotation is refused");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].path, "@");
    assert!(errors[0].message.contains("@inlined"), "{}", errors[0].message);
}

#[test]
fn verify_rejects_an_annotation_out_of_order() {
    let text = BASE.replace(
        "  @stage(checked)\n",
        "  @stage(checked)\n  @borrowed(1)\n",
    );
    let errors = coretext::verify(&text).expect_err("order is part of the grammar");
    assert!(
        errors.iter().any(|error| error.message.contains("out of order")),
        "{errors:?}"
    );
}

#[test]
fn verify_rejects_a_missing_dictionary_slot() {
    let text = with_unit(
        "\
unit Main.EchoInt :: Main.Echo
  @instance(tparams 0, subdicts 0)
  @stage(checked)
  static {0 = Main.EchoInt.echo}
end
unit Main.EchoInt.echo :: Int -> Int
  @params t0 :: Int @owned
  @stage(checked)
  body (local t0)
end
unit Main.use :: Int -> Int
  @params t0 :: Int @owned
  @stage(checked)
  body (app (dictproj (instdict Main.EchoInt) 3 Main.Echo) (local t0))
end
",
    );
    let errors = coretext::verify(&text).expect_err("slot 3 does not exist");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].unit, "Main.use");
    assert_eq!(errors[0].path, "body:callee");
    assert!(errors[0].message.contains("slot 3"), "{}", errors[0].message);
}

#[test]
fn verify_rejects_a_dictionary_class_mismatch() {
    let text = with_unit(
        "\
unit Main.EchoInt :: Main.Echo
  @instance(tparams 0, subdicts 0)
  @stage(checked)
  static {0 = Main.EchoInt.echo}
end
unit Main.EchoInt.echo :: Int -> Int
  @stage(checked)
  body (int 0)
end
unit Main.use :: Int -> Int
  @stage(checked)
  body (dictproj (instdict Main.EchoInt) 0 Main.Other)
end
",
    );
    let errors = coretext::verify(&text).expect_err("the class must be the instance's");
    assert!(
        errors.iter().any(|error| error.message.contains("Main.Other")),
        "{errors:?}"
    );
}

#[test]
fn verify_rejects_an_unresolved_global() {
    let text = BASE.replace("body (local t0)", "body (global Main.missing)");
    let errors = coretext::verify(&text).expect_err("an undefined unit is refused");
    assert_eq!(errors[0].path, "body");
    assert!(errors[0].message.contains("Main.missing"), "{}", errors[0].message);
}

#[test]
fn verify_rejects_a_bad_header_and_a_bad_span() {
    let errors = coretext::verify(common::cinch_corpus::source("core_output", "verify_rejects_a_bad_header_and_a_bad_span")).expect_err("wrong version");
    assert_eq!(errors[0].path, "header");
    let text = BASE.replace(
        "  @stage(checked)",
        "  @span Main.cinch:0:1\n  @stage(checked)",
    );
    let errors = coretext::verify(&text).expect_err("line 0 is not a source position");
    assert!(
        errors.iter().any(|error| error.path == "@span" && error.message.contains("line")),
        "{errors:?}"
    );
}

#[test]
fn diff_reports_the_documented_path() {
    // The documented shape: `Main.map:body:alt 2:field 1: left (int 1) right
    // (int 2)`. The second alternative's first field differs.
    let left = BASE.replace(
        "  body (local t0)",
        "  body (case (local t0)\n    ((con 0) (int 1))\n    ((int 1) (int 0)))",
    );
    let right = left.replace("((int 1) (int 0))", "((int 2) (int 0))");
    let divergence = coretext::diff(&left, &right).expect("the files differ");
    assert_eq!(
        divergence,
        "Main.small:body:alt 2:field 1: left (int 1) right (int 2)"
    );
    assert_eq!(coretext::diff(&left, &left), None, "identical files do not diverge");
}

#[test]
fn diff_reports_a_unit_present_on_one_side() {
    let right = with_unit(
        "\
unit Main.extra :: Nat -> Nat
  @stage(checked)
  body (int 1)
end
",
    );
    let divergence = coretext::diff(BASE, &right).expect("the files differ");
    assert_eq!(divergence, "Main.extra: only in the right file");
    assert_eq!(
        coretext::diff(&right, BASE).as_deref(),
        Some("Main.extra: only in the left file")
    );
}

#[test]
fn diff_reports_a_differing_annotation() {
    let left = BASE.replace("@stage(checked)", "@stage(checked)\n  @borrowed(1)");
    let right = BASE.replace("@stage(checked)", "@stage(checked)\n  @borrowed(2)");
    let divergence = coretext::diff(&left, &right).expect("the annotations differ");
    assert_eq!(divergence, "Main.small:@borrowed: left (1) right (2)");
}

// ------------------------------------------------------- the build's dump

#[test]
fn dump_core_lowered_matches_the_manifest_digest() {
    use sha2::{Digest, Sha256};
    let dir = std::env::temp_dir().join(format!("cinch_core_dump_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let src = common::cinch_corpus::source("core_output", "dump_core_lowered_matches_the_manifest_digest");
    let entry = dir.join("Main.cinch");
    std::fs::write(&entry, src).expect("write source");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_cinch"))
        .arg("emit-ir")
        .arg("--dump-core=lowered")
        .arg("-o")
        .arg(dir.join("main.ll"))
        .arg(&entry)
        .output()
        .expect("run cinch");
    assert!(
        output.status.success(),
        "emit-ir failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let core_path = dir.join("build/Main.core");
    let text = std::fs::read_to_string(&core_path).expect("build/Main.core");
    let manifest = std::fs::read_to_string(dir.join("build/Main.manifest.json"))
        .expect("build/Main.manifest.json");
    let digest = format!("{:x}", Sha256::digest(text.as_bytes()));
    assert!(
        manifest.contains(&format!("\"digest\":\"{digest}\"")),
        "the manifest does not record the dump's digest:\n{manifest}"
    );
    assert!(
        manifest.contains("\"stage\":\"lowered\""),
        "the manifest does not record the dump's stage"
    );
    assert!(text.contains("target aarch64") || text.contains("target x86_64"), "{text}");
    // The dump the build wrote is the dump the reader accepts.
    coretext::verify(&text).expect("the build's dump verifies");
    // The stage the mode reaches is printed: `check` cannot reach `lowered`.
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_cinch"))
        .arg("check")
        .arg("--dump-core=lowered")
        .arg(&entry)
        .output()
        .expect("run cinch check");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let checked = std::fs::read_to_string(dir.join("build/Main.checked.core"))
        .expect("build/Main.checked.core");
    assert!(checked.contains("@stage(checked)"), "{checked}");
    assert!(!checked.contains("target "), "the checked dump prints no target line");
    let checked_manifest: serde_json::Value = serde_json::from_slice(
        &std::fs::read(dir.join("build/Main.manifest.json")).expect("checked manifest"),
    ).expect("read checked manifest");
    assert_eq!(checked_manifest["simplifier"]["iterations"], 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn core_emit_writes_the_golden_file() {
    let dir = std::env::temp_dir().join(format!("cinch_core_emit_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let stage3 = common::stage3_cli::stage3_compiler();
    let name = "main";
    let src = dir.join("Main.cinch");
    std::fs::write(
        &src,
        common::cinch_corpus::source("core_output", "checked_sources_helper_is_reachable"),
    )
    .expect("write source");
    let out = dir.join(format!("{name}.core"));
    let out_again = dir.join(format!("{name}.again.core"));
    for target in [&out, &out_again] {
        let output = std::process::Command::new(&stage3)
            .arg("core")
            .arg("emit")
            .arg(&src)
            .arg("-o")
            .arg(target)
            .args(["--target", GOLDEN_TARGET])
            .output()
            .expect("run stage3 cinch core emit");
        assert!(
            output.status.success(),
            "stage3 core emit failed: stdout={} stderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let emitted = std::fs::read_to_string(&out).expect("emitted dump");
    let emitted_again = std::fs::read_to_string(&out_again).expect("second emitted dump");
    assert_eq!(emitted, emitted_again, "stage3 core emit must be deterministic");
    assert!(emitted.starts_with("core 1\n"), "expected core 1 header:\n{emitted}");
    assert!(emitted.contains(&format!("target {GOLDEN_TARGET}")), "lowered dump names target:\n{emitted}");
    // Checked dump omits target line and stays target-independent.
    let chk_arm = dir.join("checked_arm.core");
    let chk_x86 = dir.join("checked_x86.core");
    for (triple, target) in [("aarch64-apple-darwin", &chk_arm), ("x86_64-unknown-linux-gnu", &chk_x86)] {
        let o = std::process::Command::new(&stage3)
            .args(["core", "emit"])
            .arg(&src)
            .arg("-o")
            .arg(target)
            .args(["--stage=checked", "--target", triple])
            .output()
            .expect("stage3 core emit checked");
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    }
    let arm_txt = std::fs::read_to_string(&chk_arm).unwrap();
    let x86_txt = std::fs::read_to_string(&chk_x86).unwrap();
    assert!(!arm_txt.contains("target "), "checked dump omits target:\n{arm_txt}");
    assert_eq!(arm_txt, x86_txt, "checked dump is target-independent");
    // Stage 3 `core verify` accepts its own emitted dump and ALL 10 seed golden `.core` files.
    let verify_emitted = std::process::Command::new(&stage3)
        .args(["core", "verify"])
        .arg(&out)
        .output()
        .expect("run stage3 core verify on emitted");
    assert!(
        verify_emitted.status.success(),
        "stage3 core verify rejected its own dump: stdout={} stderr={}\n{emitted}",
        String::from_utf8_lossy(&verify_emitted.stdout),
        String::from_utf8_lossy(&verify_emitted.stderr)
    );
    // Also verify the emitted dump is accepted by seed `coretext::verify`.
    coretext::verify(&emitted).expect("seed coretext::verify accepts stage3 core emit");
    for entry in std::fs::read_dir(core_dir()).expect("read tests/core") {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) == Some("core") {
            let verify_golden = std::process::Command::new(&stage3)
                .args(["core", "verify"])
                .arg(&path)
                .output()
                .expect("run stage3 core verify on golden");
            assert!(
                verify_golden.status.success(),
                "stage3 core verify rejected {}: stdout={} stderr={}",
                path.display(),
                String::from_utf8_lossy(&verify_golden.stdout),
                String::from_utf8_lossy(&verify_golden.stderr)
            );
        }
    }
    // Stage 3 `core diff` reports empty exit 0 on identical files and structural path on diffs.
    let diff = std::process::Command::new(&stage3)
        .args(["core", "diff"])
        .arg(&out)
        .arg(&out)
        .output()
        .expect("run stage3 cinch core diff");
    assert_eq!(diff.status.code(), Some(0));
    assert!(diff.stdout.is_empty(), "identical files print nothing");
    let left_diff = dir.join("left.core");
    let right_diff = dir.join("right.core");
    let base_l = BASE.replace("  body (local t0)", "  body (case (local t0)\n    ((con 0) (int 1))\n    ((int 1) (int 0)))");
    let base_r = base_l.replace("((int 1) (int 0))", "((int 2) (int 0))");
    std::fs::write(&left_diff, &base_l).unwrap();
    std::fs::write(&right_diff, &base_r).unwrap();
    let diff_ne = std::process::Command::new(&stage3)
        .args(["core", "diff"])
        .arg(&left_diff)
        .arg(&right_diff)
        .output()
        .expect("run stage3 cinch core diff differing");
    assert_eq!(diff_ne.status.code(), Some(1));
    let diff_out = String::from_utf8_lossy(&diff_ne.stdout);
    assert!(
        diff_out.contains("Main.small:body:alt 2:field 1: left (int 1) right (int 2)"),
        "unexpected stage3 diff output: {diff_out}"
    );
    // Stage 3 `core verify` rejects an out-of-scope local.
    let bad_path = dir.join("bad.core");
    std::fs::write(&bad_path, BASE.replace("body (local t0)", "body (local t7)")).unwrap();
    let verify_bad = std::process::Command::new(&stage3)
        .args(["core", "verify"])
        .arg(&bad_path)
        .output()
        .expect("run stage3 core verify bad");
    assert!(!verify_bad.status.success(), "stage3 core verify must reject unbound local");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn checked_sources_helper_is_reachable() {
    // `check_sources_ifaces` is the single-module entry the corpus harness
    // does not use; keep it exercised so the two entry points cannot drift.
    let (_, ifaces) = check_sources_ifaces(
        common::cinch_corpus::source("core_output", "checked_sources_helper_is_reachable"),
        "one.cinch",
    )
    .expect("check");
    assert!(ifaces.iter().any(|iface| iface.module == "Main"));
}
