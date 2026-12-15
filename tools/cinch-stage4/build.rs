use std::env;
use std::path::PathBuf;
#[cfg(target_os = "macos")]
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=shaders/stage4_frontend.metal");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let metallib_path = out_dir.join("stage4_frontend.metallib");

    #[cfg(target_os = "macos")]
    {
        let air_path = out_dir.join("stage4_frontend.air");
        let compiled = Command::new("xcrun")
            .args([
                "-sdk",
                "macosx",
                "metal",
                "-O3",
                "-c",
                "shaders/stage4_frontend.metal",
                "-o",
            ])
            .arg(&air_path)
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
            && Command::new("xcrun")
                .args(["-sdk", "macosx", "metallib"])
                .arg(&air_path)
                .arg("-o")
                .arg(&metallib_path)
                .status()
                .map(|s| s.success())
                .unwrap_or(false);

        if !compiled {
            // Runtime `Metal.framework` compiles embedded MSL source + caches in `MTLBinaryArchive`.
            std::fs::write(&metallib_path, &[]).expect("write fallback empty metallib");
        }
    }

    #[cfg(not(target_os = "macos"))]
    {
        std::fs::write(&metallib_path, &[]).expect("write stub metallib");
    }
}
