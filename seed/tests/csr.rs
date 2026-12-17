//! Constructed Sum Results (CSR): 2-variant 0/1-word uniform sums (`Option`,
//! `Result`, user sums) returned unboxed in `{ i64, i64 }` registers with zero
//! heap allocation on direct `case`-scrutinized calls and exact Perceus RC.
//!
//! Routed through `common::build_executable` so the same suite runs against
//! both the Rust seed and the Stage 3 self-hosted compiler.

mod common;
use std::process::Command;

fn run_leak_checked(tag: &str, source: &str) -> String {
    let dir = common::project(tag, &[("Main.cinch", source)]);
    let exe = common::build_executable(&dir, "Main.cinch", "csr-test")
        .unwrap_or_else(|e| panic!("{tag}: {e}"));
    let out = Command::new(&exe)
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_RC_DEBUG", "1")
        .env("CINCH_HEAP_LIMIT", "256M")
        .output()
        .expect("run the built program");
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert_eq!(out.status.code(), Some(42), "{tag}: exit status; stderr:\n{stderr}");
    assert!(
        stderr.contains("cinch-leak: live=0 immortal=0 leaked=0"),
        "{tag}: every block must be released exactly once; stderr:\n{stderr}"
    );
    common::cleanup(&dir);
    stderr
}

#[test]
fn abort_releases_unboxed_payloads_even_without_a_field_binder() {
    run_leak_checked(
        "csr-abort",
        r#"import algebra/semigroup
import data/string (String, string-length)
import data/nat (nat-to-int)
import effect/throw (Throw, throw, try-result)

data Pair
  | Pair: String -> String -> Pair

result: String -> Result String Int
result text = if text == "" then Ok 0 else Err (text <> "!")

pair: String -> Pair
pair text = Pair (text <> "a") (text <> "b")

fail: Int -> String -> [Throw Int] Int
fail which text =
  if which == 0 then case result text of
    Ok n -> n
    _ -> throw 10
  else if which == 1 then case result text of
    Err msg -> throw (nat-to-int (string-length msg))
    Ok n -> n
  else if which == 2 then case pair text of
    Pair a _ -> throw (nat-to-int (string-length a))
  else case Pair (text <> "a") (text <> "b") of
    Pair _ b -> throw (nat-to-int (string-length b))

run: Int -> Int
run which = case try-result (fail which "abc") of
  Err n -> n
  Ok _ -> 0

main: Int
main = if run 0 == 10 && run 1 == 4 && run 2 == 4 && run 3 == 4 then 42 else 0
"#,
    );
}

#[test]
fn result_chains_with_counted_payloads_and_wildcards_are_leak_free() {
    run_leak_checked(
        "csr-result-chain",
        common::cinch_corpus::source("csr", "result_chains_with_counted_payloads_and_wildcards_are_leak_free"),
    );
}

#[test]
fn option_recursive_and_loop_paths_are_unboxed_and_leak_free() {
    run_leak_checked(
        "csr-option-loop",
        common::cinch_corpus::source("csr", "option_recursive_and_loop_paths_are_unboxed_and_leak_free"),
    );
}

#[test]
fn user_two_variant_sum_works_unboxed_and_boxed() {
    run_leak_checked(
        "csr-user-sum",
        common::cinch_corpus::source("csr", "user_two_variant_sum_works_unboxed_and_boxed"),
    );
}

#[test]
fn csr_emits_register_pair_ir_for_option_and_result() {
    let dir = common::project(
        "csr-ir-check",
        &[(
            "Main.cinch",
            common::cinch_corpus::source("csr", "csr_emits_register_pair_ir_for_option_and_result"),
        )],
    );
    let ir_path = dir.join("out.ll");
    common::drive(cinch::driver::Mode::EmitIr, &dir, "Main.cinch", Some(ir_path.clone()))
        .expect("emit IR");
    let ir = std::fs::read_to_string(&ir_path).expect("read emitted IR");
    // Both Rust seed (`#cc`) and Stage 3 (`#csr`) emit `{ i8, i64 }` workers.
    assert!(
        ir.contains("{ i8, i64 }"),
        "expected unboxed {{ i8, i64 }} CSR signature in IR"
    );
    let exe = common::build_executable(&dir, "Main.cinch", "csr-ir")
        .expect("build csr-ir");
    let out = Command::new(&exe)
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_RC_DEBUG", "1")
        .output()
        .expect("run csr-ir");
    assert_eq!(out.status.code(), Some(42));
    common::cleanup(&dir);
}
