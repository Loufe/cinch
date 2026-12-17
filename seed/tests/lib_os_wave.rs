//! Integration tests for OS/Env/File/FilePath/Process additions:
//! `Effect.Env`, `Effect.File`, `Effect.FilePath`, `Effect.Process` (`child-pid`/`child-kill`),
//! and streaming `Effect.Zip` over real disk `Effect.File` handles.
mod common;

#[test]
fn os_wave_declarations_have_canonical_documentation() {
    common::assert_documented("Effect.Env", include_str!("../../packages/stdlib/effect/env.cinch"));
    common::assert_documented("Effect.File", include_str!("../../packages/stdlib/effect/file.cinch"));
    common::assert_documented("Effect.FilePath", include_str!("../../packages/stdlib/effect/file-path.cinch"));
}

#[test]
fn env_streaming_files_filepath_and_process_pid_kill_work() {
    let dir = common::project(
        "os_wave",
        &[
            ("effect/file-utils.cinch", include_str!("../../packages/stdlib/effect/file-utils.cinch")),
            ("effect/stream.cinch", include_str!("../../packages/stdlib/effect/stream.cinch")),
            ("effect/stream/section.cinch", include_str!("../../packages/stdlib/effect/stream/section.cinch")),
            ("text/path.cinch", include_str!("../../packages/stdlib/text/path.cinch")),
            ("text/builder.cinch", include_str!("../../packages/stdlib/text/builder.cinch")),
            ("effect/env.cinch", include_str!("../../packages/stdlib/effect/env.cinch")),
            ("effect/file.cinch", include_str!("../../packages/stdlib/effect/file.cinch")),
            ("effect/file-path.cinch", include_str!("../../packages/stdlib/effect/file-path.cinch")),
            ("data/bytes/build.cinch", include_str!("../../packages/stdlib/data/bytes/build.cinch")),
            ("data/bytes/word.cinch", include_str!("../../packages/stdlib/data/bytes/word.cinch")),
            ("text/binary.cinch", include_str!("../../packages/stdlib/text/binary.cinch")),
            ("text/adler32.cinch", include_str!("../../packages/stdlib/text/adler32.cinch")),
            ("text/crc64.cinch", include_str!("../../packages/stdlib/text/crc64.cinch")),
            ("text/checksum.cinch", include_str!("../../packages/stdlib/text/checksum.cinch")),
            ("text/flate.cinch", include_str!("../../packages/stdlib/text/flate.cinch")),
            ("text/zlib.cinch", include_str!("../../packages/stdlib/text/zlib.cinch")),
            ("text/zip.cinch", include_str!("../../packages/stdlib/text/zip.cinch")),
            ("effect/zip.cinch", include_str!("../../packages/stdlib/effect/zip.cinch")),
            ("Main.cinch", main_src_src()),
        ],
    );
    assert_eq!(common::run(&dir, "Main.cinch"), 200);
    common::cleanup(&dir);
}

fn main_src_src() -> &'static str {
    common::cinch_corpus::source("lib_os_wave", "main_src")
}
