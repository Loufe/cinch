//! Foreign declarations supplied after the Cinch checker has been compiled.
mod common;

use cinch::core::PrimOp;
use std::{fs, path::Path, process::Command};

#[test]
fn runtime_intrinsics_check_their_contract_and_retain_canonical_symbols() {
    let dir = common::project(
        "source_intrinsics",
        &[("Main.cinch", include_str!("../../compiler/programs/Run.Intrinsics.cinch"))],
    );
    let exe = common::build_executable(&dir, "Main.cinch", "intrinsics")
        .expect("build the Cinch intrinsic checker");
    let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cinch/bootstrap_intrinsics");
    let run = |case: &str, status: i32| {
        let source = fs::read_to_string(cases.join(format!("{case}.cinch"))).unwrap();
        fs::write(dir.join("source.cinch"), &source).unwrap();
        let output = Command::new(&exe).current_dir(&dir).output().unwrap();
        let report = common::read_output(&dir, "intrinsic-report.txt");
        assert_eq!(
            output.status.code(), Some(status),
            "{case}; project {}\n{source}\n{report}\n{}",
            dir.display(), String::from_utf8_lossy(&output.stderr),
        );
        report
    };

    for (case, identity) in [
        ("sha256", "cinch.runtime.textSha256"),
        ("first_class", "cinch.runtime.textSha256"),
        ("named_domain", "cinch.runtime.textSha256"),
        ("f64_to_decimal", "cinch.runtime.textF64ToDecimal"),
        ("f64_from_decimal", "cinch.runtime.textF64FromDecimal"),
        ("nat_add", "cinch.runtime.natAdd"),
        ("nat_mul", "cinch.runtime.natMul"),
        ("nat_word_count", "cinch.runtime.natWordCount"),
        ("int_word_count", "cinch.runtime.intWordCount"),
        ("nat_word_at", "cinch.runtime.natWordAt"),
        ("int_word_at", "cinch.runtime.intWordAt"),
        ("eq_i64", "cinch.prim.eqI64"),
        ("wrapping_add_i64", "cinch.prim.wrappingAddI64"),
        ("wrapping_sub_i64", "cinch.prim.wrappingSubI64"),
    ] {
        // Runtime calls have a separate ABI symbol. Machine operations lower directly.
        let op = PrimOp::from_symbol(identity).unwrap();
        assert_eq!(op.symbol(), identity);
        let external = match op {
            PrimOp::Text(text) => text.extern_name(),
            PrimOp::Nat(nat) => nat.extern_name(),
            PrimOp::Int(int) => int.extern_name(),
            _ if identity.starts_with("cinch.prim.") => identity,
            _ => panic!("unexpected runtime intrinsic {identity}"),
        };
        fs::write(dir.join("identity.txt"), identity).unwrap();
        fs::write(dir.join("external.txt"), external).unwrap();
        run(case, 0);
    }

    for (case, message) in [
        ("machine_wrong_carrier", "type mismatch"),
        ("machine_wrong_result", "type mismatch"),
        ("machine_wrong_arity", "type mismatch"),
        ("machine_polymorphic", "cannot be polymorphic"),
        ("machine_unknown", "is not a cinch intrinsic"),
        ("nat_wrong_carrier", "type mismatch"),
        ("word_count_wrong_carrier", "type mismatch"),
        ("word_wrong_index", "type mismatch"),
        ("word_wrong_result", "type mismatch"),
        ("wrong_input", "type mismatch"),
        ("wrong_output", "type mismatch"),
        ("wrong_arity", "type mismatch"),
        ("polymorphic", "cannot be polymorphic"),
        ("wrong_effects", "type mismatch"),
        ("unknown_intrinsic", "is not a cinch intrinsic"),
        ("unknown_c_symbol", "accounted result effects"),
        ("wrong_abi", "requires foreign import ccall"),
        ("export", "a foreign export wraps a defined function"),
        ("duplicate", "duplicate intrinsic binding"),
        ("source_replacement", "cannot also have a source definition"),
    ] {
        let report = run(case, 4);
        assert!(report.contains(message), "{case}: expected {message:?} in {report}");
    }
    common::cleanup(&dir);
}
