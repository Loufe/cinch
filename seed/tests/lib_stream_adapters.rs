//! Integration tests for streaming adapters over `Effect.Stream`:
//! `Effect.Tar`, `Effect.Zip`, `Effect.Json`, and `Effect.TextProto`.
mod common;

#[test]
fn stream_adapters_have_canonical_documentation() {
    common::assert_documented("Effect.Tar", include_str!("../../packages/stdlib/effect/tar.cinch"));
    common::assert_documented("Effect.Zip", include_str!("../../packages/stdlib/effect/zip.cinch"));
    common::assert_documented("Effect.Json", include_str!("../../packages/stdlib/effect/json.cinch"));
    common::assert_documented("Effect.TextProto", include_str!("../../packages/stdlib/effect/text-proto.cinch"));
}

#[test]
fn tar_zip_json_and_textproto_stream_adapters_work() {
    let dir = common::project("stream_adapters", &[("Main.cinch", main_src_src())]);
    assert_eq!(common::run(&dir, "Main.cinch"), 200);
    common::cleanup(&dir);
}

fn main_src_src() -> &'static str {
    common::cinch_corpus::source("lib_stream_adapters", "main_src")
}
