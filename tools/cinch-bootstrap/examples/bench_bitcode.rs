//! Replay native -O2 codegen and linking from an existing --keep-inputs build.
//! Bitcode encoding is timed separately, so the two backend measurements
//! estimate the benefit if the frontend could emit bitcode at no extra cost.
//!
//! cargo run --offline --manifest-path tools/cinch-bootstrap/Cargo.toml \
//!   --example bench_bitcode -- build/replay 8

use cinch_bootstrap::{json, sys};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;
use std::{env, fs, io, thread};

fn clang() -> Command {
    let mut cmd = Command::new(env::var_os("CINCH_CLANG").unwrap_or_else(|| "clang".into()));
    cmd.args(["-O2", "-Wno-override-module"]);
    cmd
}

fn batch(
    jobs: usize,
    label: &str,
    inputs: &[PathBuf],
    outputs: &[PathBuf],
    flags: &[&str],
) -> io::Result<()> {
    let next = AtomicUsize::new(0);
    let start = Instant::now();
    let user = thread::scope(|scope| {
        let workers: Vec<_> = (0..jobs)
            .map(|_| {
                scope.spawn(|| {
                    let mut user = 0;
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(src) = inputs.get(i) else {
                            return Ok::<_, io::Error>(user);
                        };
                        let usage = sys::run_command_measured(
                            clang()
                                .arg("-c")
                                .args(flags)
                                .arg(src)
                                .arg("-o")
                                .arg(&outputs[i]),
                        )?;
                        if usage.exit_code != 0 {
                            return Err(io::Error::other(format!(
                                "clang refused {}",
                                src.display()
                            )));
                        }
                        user += usage.user_cpu_ms;
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .map(|w| w.join().unwrap())
            .sum::<io::Result<u64>>()
    })?;
    println!(
        "{label}: {} ms wall, {user} ms user",
        start.elapsed().as_millis()
    );
    Ok(())
}

fn bytes(files: &[PathBuf]) -> io::Result<u64> {
    files.iter().map(|p| fs::metadata(p).map(|m| m.len())).sum()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let build = PathBuf::from(
        args.next()
            .ok_or("expected --keep-inputs build directory")?,
    );
    let jobs = args
        .next()
        .unwrap_or_else(|| "8".into())
        .parse::<std::num::NonZeroUsize>()?
        .get();
    let manifest = json::parse(&fs::read_to_string(build.join("link-objects.json"))?)?;
    let base = Path::new(
        manifest
            .get_str("base_object")
            .ok_or("missing base object")?,
    );
    let target = manifest.get_str("target").ok_or("missing target")?;
    let (flags, link): (&[&str], &[&str]) = if target.contains("apple") {
        (&[], &["-Wl,-dead_strip"])
    } else if target.contains("linux") {
        (
            &["-ffunction-sections", "-fdata-sections"],
            &["-Wl,--gc-sections", "-ldl", "-lpthread", "-lm"],
        )
    } else {
        return Err(format!("unsupported target {target}").into());
    };
    let mut text = vec![];
    for object in manifest
        .get("objects")
        .and_then(json::Json::as_array)
        .ok_or("missing objects")?
    {
        let mut path = build
            .join(object.as_str().ok_or("invalid object path")?)
            .with_extension("ll");
        // Unsharded inputs stay at the module root.
        if !path.exists() && path.ends_with("unit.shard0.ll") {
            path = path
                .parent()
                .and_then(Path::parent)
                .ok_or("missing module directory")?
                .join("unit.ll");
        }
        if !path.is_file() {
            return Err(format!("missing {}, rebuild with --keep-inputs", path.display()).into());
        }
        text.push(path);
    }
    if text.is_empty() || text.iter().collect::<HashSet<_>>().len() != text.len() {
        return Err("expected one distinct IR input per object".into());
    }
    let dir = sys::TempDir::new("bench-bitcode-")?;
    let paths = |root: &Path, ext: &str| {
        (0..text.len())
            .map(|i| root.join(format!("{i}.{ext}")))
            .collect::<Vec<_>>()
    };
    let binary = paths(dir.path(), "bc");
    batch(
        jobs,
        "encode",
        &text,
        &binary,
        &["-emit-llvm", "-Xclang", "-disable-llvm-passes"],
    )?;
    println!(
        "{} inputs, {} text bytes, {} bitcode bytes",
        text.len(),
        bytes(&text)?,
        bytes(&binary)?
    );
    let replay = |name: &str, inputs: &[PathBuf]| -> io::Result<_> {
        let home = dir.path().join(name);
        fs::create_dir(&home)?;
        let objects = paths(&home, "o");
        batch(jobs, name, inputs, &objects, flags)?;
        let exe = home.join("cinch");
        let start = Instant::now();
        if !clang()
            .args(&objects)
            .arg(base)
            .arg(base.with_file_name("libcinchruntime.a"))
            .args(link)
            .arg("-o")
            .arg(&exe)
            .status()?
            .success()
        {
            return Err(io::Error::other("compiler link failed"));
        }
        println!("{name} link: {} ms wall", start.elapsed().as_millis());
        Ok((objects, exe))
    };
    let (old, a) = replay("text", &text)?;
    let (new, b) = replay("bitcode", &binary)?;
    for (i, (x, y)) in old.iter().zip(new).enumerate() {
        if fs::read(x)? != fs::read(y)? {
            return Err(format!("object differs for {}", text[i].display()).into());
        }
    }
    if fs::read(a)? != fs::read(b)? {
        return Err("linked compiler bytes differ".into());
    }
    println!("All objects and linked executables are byte-identical");
    Ok(())
}
