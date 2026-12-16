//! Exercise the same source programs with the seed and bootstrapped frontend.
mod common;

fn run(suite: &str, case: &str) {
    let source = std::fs::read_to_string(format!("tests/cinch/{suite}/{case}.cinch")).unwrap();
    // Quarantining every temporary in 200 signatures and their independent
    // double-and-add references exhausts the heap. Keep the 32 MiB cap and
    // leak check, but recycle freed blocks in that workload.
    let env: &[(&str, &str)] = if case == "curve_arithmetic" {
        &[("CINCH_RC_DEBUG", "0")]
    } else {
        &[]
    };
    let (code, output) = common::source_frontend::run_project_source_io(&source, &[], env).unwrap();
    assert_eq!(code, 0, "{suite}/{case}: {output}");
}

#[test]
fn string_boundaries() {
    run("string_fast", "boundaries");
}
#[test]
fn self_tail_loop() {
    run("value_records", "self_tail_loop");
}

#[test]
fn mutual_tail_calls() {
    run("value_records", "mutual_tail_calls");
}

#[test]
fn ordered_fields() {
    run("simplify_late", "ordered_fields");
}

#[test]
fn checked_options() {
    run("simplify_late", "checked_options");
}

#[test]
fn hmac_sha256() {
    run("crypto_kat", "hmac_sha256");
}

#[test]
fn aes_key_schedule() {
    run("crypto_kat", "aes_key_schedule");
}

#[test]
fn modular_inverse() {
    run("crypto_kat", "modular_inverse");
}

#[test]
fn curve_arithmetic() {
    run("crypto_kat", "curve_arithmetic");
}
