use std::env;
use std::path::PathBuf;
#[cfg(target_os = "macos")]
use std::process::Command;

// Generate both consumers from the full parser's literal U8 definitions.
// The fallback runtime Metal compiler must see exactly the offline source.
fn emit_token_tags(out: &std::path::Path) -> PathBuf {
    const SOURCE: &str = "../../compiler/cinch/parse/token-soa.cinch";
    println!("cargo:rerun-if-changed={SOURCE}");
    let source = std::fs::read_to_string(SOURCE).expect("read Cinch token tags");
    let mut rust = String::new();
    let mut metal = String::new();
    let mut seen = std::collections::BTreeSet::new();
    for line in source.lines() {
        let Some(def) = line.trim().strip_prefix("tok-tag-") else {
            continue;
        };
        let Some((name, value)) = def.split_once('=') else {
            continue;
        };
        let name = name.trim().replace('-', "_").to_ascii_uppercase();
        let value: u8 = value.trim().parse().expect("expected literal U8 token tag");
        assert!(seen.insert(value), "duplicate token tag {value}");
        rust.push_str(&format!("pub const TOK_{name}: u8 = {value};\n"));
        metal.push_str(&format!("constant uchar TOK_{name} = {value};\n"));
    }
    assert!(
        seen.iter().copied().eq(0..20),
        "expected dense token tags 0..19"
    );
    const BOUNDARY: &str = "../../compiler/cinch/parse/boundary.cinch";
    println!("cargo:rerun-if-changed={BOUNDARY}");
    let flags = std::fs::read_to_string(BOUNDARY).expect("read shared token flags");
    let mut mask = 0u8;
    for (cinch, name) in [
        ("fl-line-start", "LINE_START"),
        ("fl-col0", "COL0"),
        ("tok-flag-open", "OPEN_DELIM"),
        ("tok-flag-close", "CLOSE_DELIM"),
    ] {
        let bit: u8 = flags
            .lines()
            .filter_map(|line| line.split_once('='))
            .find(|(lhs, _)| lhs.trim() == cinch)
            .unwrap_or_else(|| panic!("missing token flag {cinch}"))
            .1
            .trim()
            .parse()
            .expect("expected literal U8 token flag");
        assert!(
            bit.is_power_of_two() && mask & bit == 0,
            "invalid flag {cinch}"
        );
        mask |= bit;
        rust.push_str(&format!("pub const FLAG_{name}: u8 = {bit};\n"));
        metal.push_str(&format!("constant uchar FLAG_{name} = {bit};\n"));
    }
    std::fs::write(out.join("token_tags.rs"), rust).expect("write Rust token tags");
    let shader = include_str!("shaders/stage4_frontend.metal");
    let path = out.join("stage4_frontend.metal");
    std::fs::write(&path, shader.replace("// TOKEN_TAGS_FROM_CINCH", &metal))
        .expect("write Metal frontend");
    path
}

fn main() {
    println!("cargo:rerun-if-changed=shaders/stage4_frontend.metal");
    println!("cargo:rerun-if-changed=shaders/machine_bfs.metal");
    println!("cargo:rerun-if-changed=shaders/dict_resolve.metal");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let _frontend = emit_token_tags(&out_dir);
    let metallib_path = out_dir.join("stage4_frontend.metallib");
    let bfs_metallib_path = out_dir.join("machine_bfs.metallib");
    let dict_metallib_path = out_dir.join("dict_resolve.metallib");

    #[cfg(target_os = "macos")]
    {
        for (src_rel, air_name, out_path) in [
            (
                _frontend.to_str().expect("Metal source path"),
                "stage4_frontend.air",
                &metallib_path,
            ),
            (
                "shaders/machine_bfs.metal",
                "machine_bfs.air",
                &bfs_metallib_path,
            ),
            (
                "shaders/dict_resolve.metal",
                "dict_resolve.air",
                &dict_metallib_path,
            ),
        ] {
            let air_path = out_dir.join(air_name);
            let compiled = Command::new("xcrun")
                .args(["-sdk", "macosx", "metal", "-O3", "-c", src_rel, "-o"])
                .arg(&air_path)
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
                && Command::new("xcrun")
                    .args(["-sdk", "macosx", "metallib"])
                    .arg(&air_path)
                    .arg("-o")
                    .arg(out_path)
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);

            if !compiled {
                // Runtime `Metal.framework` compiles embedded MSL source directly.
                std::fs::write(out_path, &[]).expect("write fallback empty metallib");
            }
        }
    }

    #[cfg(not(target_os = "macos"))]
    {
        std::fs::write(&metallib_path, &[]).expect("write stub metallib");
        std::fs::write(&bfs_metallib_path, &[]).expect("write stub bfs metallib");
        std::fs::write(&dict_metallib_path, &[]).expect("write stub dict metallib");
    }
}
