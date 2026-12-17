use std::env;
use std::path::PathBuf;
#[cfg(target_os = "macos")]
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=shaders/stage4_frontend.metal");
    println!("cargo:rerun-if-changed=shaders/machine_bfs.metal");
    println!("cargo:rerun-if-changed=shaders/dict_resolve.metal");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let metallib_path = out_dir.join("stage4_frontend.metallib");
    let bfs_metallib_path = out_dir.join("machine_bfs.metallib");
    let dict_metallib_path = out_dir.join("dict_resolve.metallib");

    #[cfg(target_os = "macos")]
    {
        for (src_rel, air_name, out_path) in [
            ("shaders/stage4_frontend.metal", "stage4_frontend.air", &metallib_path),
            ("shaders/machine_bfs.metal", "machine_bfs.air", &bfs_metallib_path),
            ("shaders/dict_resolve.metal", "dict_resolve.air", &dict_metallib_path),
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
