//! End-to-end verification of ported old-lane improvements:
//! - 64-byte SIMD byte-count accumulation (`data/bytes/search`, from `research-20261207-bytes`)
//! - Zero-division Neri-Schneider EAF calendar conversions (`data/time/date`, from `research-20261206-dragonbox`)
//! - Multiplicative Nat index lower-bound coverage refutation (`compiler/cinch/infer/imports.cinch`, from `research-20261208-elab-core`)
//!
//! Routed through `common::source_frontend` so every test runs on both the Rust
//! seed and the Stage 3 self-hosted compiler.

mod common;

use common::source_frontend::run_source;

fn expect_run(name: &str, src: &str, expected: i32) {
    match run_source(src) {
        Ok(code) => assert_eq!(code, expected, "{name}: expected exit {expected}, got {code}"),
        Err(e) => panic!("{name}: compilation failed: {e}"),
    }
}

#[test]
fn simd_bulk_byte_count_crosses_64_byte_boundaries() {
    expect_run(
        "simd-bulk-byte-count",
        common::cinch_corpus::source("old_lanes_port", "simd_bulk_byte_count_crosses_64_byte_boundaries"),
        0,
    );
}

#[test]
fn neri_schneider_eaf_calendar_round_trips() {
    expect_run(
        "neri-schneider-eaf",
        common::cinch_corpus::source("old_lanes_port", "neri_schneider_eaf_calendar_round_trips"),
        0,
    );
}

#[test]
fn multiplicative_nat_index_lower_bound_coverage() {
    expect_run(
        "multiplicative-nat-coverage",
        common::cinch_corpus::source("old_lanes_port", "multiplicative_nat_index_lower_bound_coverage"),
        0,
    );
}
