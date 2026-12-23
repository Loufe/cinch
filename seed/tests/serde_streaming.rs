//! Slice 6: format-agnostic streaming `SerSink` / `DeSource` records.

mod common;

use std::process::Command;

fn run_program(tag: &str, source: &str) -> i32 {
    let dir = common::project(tag, &[("Main.cinch", source)]);
    let exe = common::build(&dir, "Main.cinch", "prog").expect("build streaming serde program");
    let out = Command::new(&exe)
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_RC_DEBUG", "1")
        .output()
        .expect("run streaming serde program");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("leaked=0"), "{tag}: {stderr}");
    out.status.code().expect("exit code")
}

#[test]
fn serialize_i64_streams_through_callback_record() {
    let source =
        common::cinch_corpus::source("serde_streaming", "serialize_i64_streams_through_callback_record");
    assert_eq!(run_program("serde-serialize-i64", source), 99);
}

#[test]
fn deserialize_i64_streams_through_callback_record() {
    let source = common::cinch_corpus::source(
        "serde_streaming",
        "deserialize_i64_streams_through_callback_record",
    );
    assert_eq!(run_program("serde-deserialize-i64", source), 1);
}

#[test]
fn serialize_list_streams_length_and_elements() {
    let source =
        common::cinch_corpus::source("serde_streaming", "serialize_list_streams_length_and_elements");
    assert_eq!(run_program("serde-serialize-list", source), 99);
}

#[test]
fn serialize_option_streams_record_callbacks() {
    let source = common::cinch_corpus::source("serde_streaming", "serialize_option_streams_record_callbacks");
    assert_eq!(run_program("serde-serialize-option", source), 0);
}

#[test]
fn serialize_result_streams_record_callbacks() {
    let source = common::cinch_corpus::source("serde_streaming", "serialize_result_streams_record_callbacks");
    assert_eq!(run_program("serde-serialize-result", source), 0);
}

#[test]
fn deserialize_option_reads_record_callbacks() {
    let source = common::cinch_corpus::source("serde_streaming", "deserialize_option_reads_record_callbacks");
    assert_eq!(run_program("serde-deserialize-option", source), 1);
}

#[test]
fn deserialize_result_reads_record_callbacks() {
    let source = common::cinch_corpus::source("serde_streaming", "deserialize_result_reads_record_callbacks");
    assert_eq!(run_program("serde-deserialize-result", source), 1);
}

#[test]
fn deserialize_list_reads_elements() {
    let source = common::cinch_corpus::source("serde_streaming", "deserialize_list_reads_elements");
    assert_eq!(run_program("serde-deserialize-list", source), 1);
}

#[test]
fn serialize_tuple_records_fields() {
    let source = common::cinch_corpus::source("serde_streaming", "serialize_tuple_records_fields");
    assert_eq!(run_program("serde-serialize-tuple", source), 0);
}

#[test]
fn decode_mixed_pair_with_folded_trace_segment() {
    let source =
        common::cinch_corpus::source("serde_streaming", "decode_mixed_pair_with_folded_trace_segment");
    assert_eq!(run_program("serde-repeated-frames", source), 7);
}

#[test]
fn deserialize_caught_reconstructs_error_and_trace() {
    let source = common::cinch_corpus::source(
        "serde_streaming",
        "deserialize_caught_reconstructs_error_and_trace",
    );
    assert_eq!(run_program("serde-deserialize-caught", source), 1);
}

#[test]
fn deserialize_error_report_reconstructs_fields() {
    let source =
        common::cinch_corpus::source("serde_streaming", "deserialize_error_report_reconstructs_fields");
    assert_eq!(run_program("serde-deserialize-error-report", source), 1);
}

#[test]
fn binary_round_trip_reconstructs_both_result_arms_and_the_unwind_order() {
    let source = common::cinch_corpus::source(
        "serde_streaming",
        "binary_round_trip_reconstructs_both_result_arms_and_the_unwind_order",
    );
    assert_eq!(run_program("serde-binary-caught", source), 7);
}

#[test]
fn binary_rejects_malformed_frames_and_trailing_data() {
    let source = common::cinch_corpus::source(
        "serde_streaming",
        "binary_rejects_malformed_frames_and_trailing_data",
    );
    assert_eq!(run_program("serde-binary-invalid", source), 7);
}

#[test]
fn json_streams_escaped_frames_and_nested_list_boundaries() {
    let source = common::cinch_corpus::source(
        "serde_streaming",
        "json_streams_escaped_frames_and_nested_list_boundaries",
    );
    assert_eq!(run_program("serde-json-caught", source), 7);
}

#[test]
fn json_decodes_external_records_and_refuses_invalid_tags_fields_and_counts() {
    let source = common::cinch_corpus::source(
        "serde_streaming",
        "json_decodes_external_records_and_refuses_invalid_tags_fields_and_counts",
    );
    assert_eq!(run_program("serde-json-external", source), 7);
}

#[test]
fn registry_reconstructs_live_heterogeneous_causes_and_metadata() {
    let source = common::cinch_corpus::source(
        "serde_streaming",
        "registry_reconstructs_live_heterogeneous_causes_and_metadata",
    );
    assert_eq!(run_program("serde-registry", source), 7);
}

#[test]
fn generated_registry_distinguishes_applied_types() {
    let source = common::cinch_corpus::source(
        "serde_streaming",
        "generated_registry_distinguishes_applied_types",
    );
    assert_eq!(
        run_program("generated-registry-distinguishes-applied-types", source),
        7
    );
}

#[test]
fn generated_registry_round_trips_causes_and_nested_metadata() {
    let source = common::cinch_corpus::source(
        "serde_streaming",
        "generated_registry_round_trips_causes_and_nested_metadata",
    );
    assert_eq!(
        run_program(
            "generated-registry-round-trips-causes-and-nested-metadata",
            source
        ),
        7
    );
}

#[test]
fn extension_cannot_add_a_variant_to_a_closed_trace() {
    let source = common::cinch_corpus::source(
        "serde_streaming",
        "extension_cannot_add_a_variant_to_a_closed_trace",
    );
    let error = common::source_frontend::check_sources(source, "closed-trace").unwrap_err();
    assert!(error.contains("E-OPEN-NOT-OPEN"), "{error}");
}

#[test]
fn traced_parameters_are_live_but_redacted_values_never_reach_a_codec() {
    let source = common::cinch_corpus::source(
        "serde_streaming",
        "traced_parameters_are_live_but_redacted_values_never_reach_a_codec",
    );
    assert_eq!(run_program("serde-trace-attrs", source), 7);
}

#[test]
fn translated_cause_survives_partial_rethrow_but_not_recovery() {
    let source = common::cinch_corpus::source(
        "serde_streaming",
        "translated_cause_survives_partial_rethrow_but_not_recovery",
    );
    assert_eq!(run_program("serde-translated", source), 7);
}

#[test]
fn registry_preserves_identity_without_source() {
    let library =
        common::cinch_corpus::source("serde_streaming", "registry_preserves_identity_without_source");
    let app = common::cinch_corpus::source("serde_streaming", "registry_preserves_identity_without_source_2");
    assert_eq!(common::run_package_client("reports", library, app), 7);
}
