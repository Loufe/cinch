//! End-to-end tests for numeric literal improvements (hex `0x`, binary `0b`,
//! octal `0o`, strict `_` digit separators) and multiline string literals
//! (Ruby squiggly heredocs `<<~DELIM` / `<<~'DELIM'` and dedented
//! triple-quoted strings `"""..."""`).
//!
//! Routed through `common::source_frontend` so every test runs against both
//! the Rust seed and the Stage 3 self-hosted compiler.

mod common;

use common::source_frontend::{check_sources, run_source};

fn expect_run(name: &str, src: &str, expected: i32) {
    match run_source(src) {
        Ok(code) => assert_eq!(code, expected, "{name}: expected exit {expected}, got {code}"),
        Err(e) => panic!("{name}: compilation failed: {e}"),
    }
}

fn expect_reject(name: &str, src: &str) {
    if check_sources(src, "<test>").is_ok() {
        panic!("{name}: expected lexical/parse error, but the program checked");
    }
}

#[test]
fn numeric_radices_and_underscores_run() {
    expect_run(
        "numeric-literals",
        common::cinch_corpus::source("literals", "numeric_radices_and_underscores_run"),
        0,
    );
}

#[test]
fn malformed_numeric_literals_rejected() {
    for (name, lit) in [
        ("empty-hex", "0x"),
        ("empty-bin", "0b"),
        ("empty-oct", "0o"),
        ("leading-hex-us", "0x_FF"),
        ("leading-bin-us", "0b_10"),
        ("leading-oct-us", "0o_77"),
        ("double-dec-us", "1__000"),
        ("trailing-dec-us", "100_"),
        ("trailing-hex-us", "0xFF_"),
        ("trailing-bin-us", "0b10_"),
        ("trailing-oct-us", "0o77_"),
        ("bad-bin-digit", "0b102"),
        ("bad-oct-digit", "0o78"),
        ("bad-hex-digit", "0x1g"),
        ("us-before-dot", "1_.5"),
        ("us-after-dot", "1._5"),
        ("us-before-exp", "1_e2"),
        ("us-after-exp", "1e_2"),
        ("us-after-exp-sign", "1e+_2"),
        ("trailing-frac-us", "1.5_"),
        ("trailing-exp-us", "1e10_"),
    ] {
        let src = common::cinch_corpus::fill(&common::cinch_corpus::source("literals", "malformed_numeric_literals_rejected"), &[("_n_lit", &(lit).to_string())]);
        expect_reject(name, &src);
    }
}

#[test]
fn multiline_heredocs_and_triple_quotes_run() {
    expect_run(
        "multiline-strings",
        common::cinch_corpus::source("literals", "multiline_heredocs_and_triple_quotes_run"),
        0,
    );
}

#[test]
fn unterminated_multiline_strings_rejected() {
    expect_reject("unterminated-triple", common::cinch_corpus::source("literals", "unterminated_multiline_strings_rejected"));
    expect_reject("unterminated-heredoc", common::cinch_corpus::source("literals", "unterminated_multiline_strings_rejected_2"));
    expect_reject("unterminated-heredoc-delim", common::cinch_corpus::source("literals", "unterminated_multiline_strings_rejected_3"));
}
