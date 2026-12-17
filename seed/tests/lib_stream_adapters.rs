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
    let dir = common::project(
        "stream_adapters",
        &[
            ("effect/stream.cinch", include_str!("../../packages/stdlib/effect/stream.cinch")),
            ("effect/stream/section.cinch", include_str!("../../packages/stdlib/effect/stream/section.cinch")),
            ("effect/net.cinch", include_str!("../../packages/stdlib/effect/net.cinch")),
            ("data/bytes/build.cinch", include_str!("../../packages/stdlib/data/bytes/build.cinch")),
            ("data/bytes/word.cinch", include_str!("../../packages/stdlib/data/bytes/word.cinch")),
            ("text/binary.cinch", include_str!("../../packages/stdlib/text/binary.cinch")),
            ("text/adler32.cinch", include_str!("../../packages/stdlib/text/adler32.cinch")),
            ("text/crc64.cinch", include_str!("../../packages/stdlib/text/crc64.cinch")),
            ("text/checksum.cinch", include_str!("../../packages/stdlib/text/checksum.cinch")),
            ("text/flate.cinch", include_str!("../../packages/stdlib/text/flate.cinch")),
            ("text/zlib.cinch", include_str!("../../packages/stdlib/text/zlib.cinch")),
            ("text/tar.cinch", include_str!("../../packages/stdlib/text/tar.cinch")),
            ("effect/tar.cinch", include_str!("../../packages/stdlib/effect/tar.cinch")),
            ("text/zip.cinch", include_str!("../../packages/stdlib/text/zip.cinch")),
            ("effect/zip.cinch", include_str!("../../packages/stdlib/effect/zip.cinch")),
            ("text/json/binary32.cinch", include_str!("../../packages/stdlib/text/json/binary32.cinch")),
            ("text/json/value.cinch", include_str!("../../packages/stdlib/text/json/value.cinch")),
            ("effect/json.cinch", include_str!("../../packages/stdlib/effect/json.cinch")),
            ("text/text-proto.cinch", include_str!("../../packages/stdlib/text/text-proto.cinch")),
            ("effect/text-proto.cinch", include_str!("../../packages/stdlib/effect/text-proto.cinch")),
            ("Main.cinch", main_src_src()),
        ],
    );
    assert_eq!(common::run(&dir, "Main.cinch"), 200);
    common::cleanup(&dir);
}

fn main_src_src() -> &'static str {
    common::cinch_corpus::source("lib_stream_adapters", "main_src")
}
