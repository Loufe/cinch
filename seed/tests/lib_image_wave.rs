//! Integration tests for `Image.Geometry`, `Image.Decode`, `Image.Png` ancillary
//! chunks/compression options, and `Image.Gif` quantization/dithering.
mod common;

#[test]
fn image_wave_declarations_have_canonical_documentation() {
    common::assert_documented("Image.Geometry", include_str!("../../packages/stdlib/image/geometry.cinch"));
    common::assert_documented("Image.Decode", include_str!("../../packages/stdlib/image/decode.cinch"));
    common::assert_documented("Image.Png", include_str!("../../packages/stdlib/image/png.cinch"));
    common::assert_documented("Image.Gif", include_str!("../../packages/stdlib/image/gif.cinch"));
}

#[test]
fn image_geometry_decode_png_meta_and_gif_quantize_work() {
    let dir = common::project(
        "image_wave",
        &[
            ("image/raster.cinch", include_str!("../../packages/stdlib/image/raster.cinch")),
            ("image/geometry.cinch", include_str!("../../packages/stdlib/image/geometry.cinch")),
            ("image/png.cinch", include_str!("../../packages/stdlib/image/png.cinch")),
            ("image/gif.cinch", include_str!("../../packages/stdlib/image/gif.cinch")),
            ("image/jpeg.cinch", include_str!("../../packages/stdlib/image/jpeg.cinch")),
            ("image/decode.cinch", include_str!("../../packages/stdlib/image/decode.cinch")),
            ("text/flate.cinch", include_str!("../../packages/stdlib/text/flate.cinch")),
            ("text/zlib.cinch", include_str!("../../packages/stdlib/text/zlib.cinch")),
            ("text/lzw.cinch", include_str!("../../packages/stdlib/text/lzw.cinch")),
            ("text/checksum.cinch", include_str!("../../packages/stdlib/text/checksum.cinch")),
            ("text/adler32.cinch", include_str!("../../packages/stdlib/text/adler32.cinch")),
            ("text/crc64.cinch", include_str!("../../packages/stdlib/text/crc64.cinch")),
            ("text/binary.cinch", include_str!("../../packages/stdlib/text/binary.cinch")),
            ("data/bytes/build.cinch", include_str!("../../packages/stdlib/data/bytes/build.cinch")),
            ("data/bytes/word.cinch", include_str!("../../packages/stdlib/data/bytes/word.cinch")),
            ("Main.cinch", main_src_src()),
        ],
    );
    assert_eq!(common::run(&dir, "Main.cinch"), 200);
    common::cleanup(&dir);
}

fn main_src_src() -> &'static str {
    common::cinch_corpus::source("lib_image_wave", "main_src")
}
