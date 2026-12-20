//! Replay native -O2 codegen and linking from a stage with retained IR.
//! Use the directory containing link-objects.json and the module shards.
//!
//! Compare text and pre-encoded bitcode both as files and over stdin.
//! The separate encode pass is excluded from all four replay times. The
//! assemble-pipe pass includes both processes and streams the encoder's
//! stdout directly to Clang without an intermediate file.
//!
//! This isolates the backend. It launches Clang per input without bootstrap's
//! PGO, batching, cache or concurrent frontend work. User CPU is summed over
//! child processes and excludes Rust's pipe copies. Compare every object
//! and linked executable against the text-file replay.
//!
//! cargo run --release --offline --manifest-path tools/cinch-bootstrap/Cargo.toml \
//!   --example bench_bitcode -- build/bootstrap/stage3 16

use cinch_bootstrap::{json, shard_ir, sys};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;
use std::time::Instant;
use std::{env, fs, io, thread};

fn clang() -> Command {
    static DRIVER: OnceLock<(String, Vec<String>)> = OnceLock::new();
    let (path, flags) = DRIVER.get_or_init(|| {
        let default = if cfg!(target_os = "macos") {
            "/usr/bin/clang"
        } else {
            "clang"
        };
        let driver = env::var("CINCH_CLANG").unwrap_or_else(|_| default.into());
        shard_ir::ir_driver(&driver, None, &shard_ir::ir_compile_flags(2))
    });
    let mut cmd = Command::new(path);
    cmd.args(flags);
    cmd
}

const ENCODE: &[&str] = &["-emit-llvm", "-Xclang", "-disable-llvm-passes"];

#[derive(Clone, Copy)]
enum Input {
    File,
    Pipe,
    AssembleAndPipe,
}

fn compile(src: &Path, dst: &Path, flags: &[&str], input: Input) -> io::Result<u64> {
    let mut backend = clang();
    backend.arg("-c").args(flags).arg("-o").arg(dst);
    let mut user = 0;
    let usage = match input {
        Input::File => sys::run_command_measured(backend.arg(src))?,
        Input::Pipe => {
            let mut source = fs::File::open(src)?;
            let start = Instant::now();
            let mut child = backend
                .args(["-x", "ir", "-"])
                .stdin(Stdio::piped())
                .spawn()?;
            let transfer = io::copy(&mut source, &mut child.stdin.take().unwrap());
            let usage = sys::wait_child_measured(child, start)?;
            transfer?;
            usage
        }
        Input::AssembleAndPipe => {
            let start = Instant::now();
            let mut encoder = clang()
                .arg("-c")
                .args(ENCODE)
                .arg(src)
                .args(["-o", "-"])
                .stdout(Stdio::piped())
                .spawn()?;
            // Hand the read end directly to LLVM. Drop the parent's copy even
            // on spawn failure so the encoder cannot block on a full pipe.
            backend
                .args(["-x", "ir", "-"])
                .stdin(encoder.stdout.take().unwrap());
            let consumer = sys::run_command_measured(&mut backend);
            drop(backend);
            let producer = sys::wait_child_measured(encoder, start)?;
            let consumer = consumer?;
            if producer.exit_code != 0 {
                return Err(io::Error::other(format!(
                    "bitcode encoding failed for {}",
                    src.display()
                )));
            }
            user += producer.user_cpu_ms;
            consumer
        }
    };
    if usage.exit_code != 0 {
        return Err(io::Error::other(format!("clang refused {}", src.display())));
    }
    Ok(user + usage.user_cpu_ms)
}

fn batch(
    jobs: usize,
    label: &str,
    inputs: &[PathBuf],
    outputs: &[PathBuf],
    flags: &[&str],
    input: Input,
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
                        user += compile(src, &outputs[i], flags, input)?;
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
    batch(jobs, "encode", &text, &binary, ENCODE, Input::File)?;
    println!(
        "{} inputs, {} text bytes, {} bitcode bytes",
        text.len(),
        bytes(&text)?,
        bytes(&binary)?
    );
    let replay = |name: &str, inputs: &[PathBuf], input| -> io::Result<_> {
        let home = dir.path().join(name);
        fs::create_dir(&home)?;
        let objects = paths(&home, "o");
        batch(jobs, name, inputs, &objects, flags, input)?;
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
    let (old, a) = replay("text", &text, Input::File)?;
    for (name, sources, input) in [
        ("bitcode", &binary, Input::File),
        ("bitcode-pipe", &binary, Input::Pipe),
        ("text-pipe", &text, Input::Pipe),
        ("assemble-pipe", &text, Input::AssembleAndPipe),
    ] {
        let (new, b) = replay(name, sources, input)?;
        for (i, (x, y)) in old.iter().zip(new).enumerate() {
            if fs::read(x)? != fs::read(y)? {
                return Err(format!("{name} object differs for {}", text[i].display()).into());
            }
        }
        if fs::read(&a)? != fs::read(b)? {
            return Err(format!("{name} linked compiler bytes differ").into());
        }
    }
    println!("All objects and linked executables are byte-identical");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_and_pipe_paths_preserve_native_code() -> io::Result<()> {
        let temp = sys::TempDir::new("bitcode replay ")?;
        let text = temp.path().join("input.ll");
        let binary = temp.path().join("input.bc");
        let object = temp.path().join("output.o");
        fs::write(
            &text,
            "source_filename = \"example\"\ndefine i32 @identity(i32 %x) { ret i32 %x }\n",
        )?;
        compile(&text, &object, &[], Input::File)?;
        let expected = fs::read(&object)?;
        assert!(!expected.is_empty());
        compile(&text, &binary, ENCODE, Input::File)?;
        for (src, input) in [
            (&binary, Input::File),
            (&binary, Input::Pipe),
            (&text, Input::Pipe),
            (&text, Input::AssembleAndPipe),
        ] {
            fs::remove_file(&object)?;
            compile(src, &object, &[], input)?;
            assert_eq!(fs::read(&object)?, expected);
        }
        Ok(())
    }

    #[test]
    fn failed_encoder_cannot_be_masked_by_an_empty_module() -> io::Result<()> {
        let temp = sys::TempDir::new("bitcode failure ")?;
        let text = temp.path().join("invalid.ll");
        fs::write(&text, "invalid IR")?;
        let err = compile(
            &text,
            &temp.path().join("out.o"),
            &[],
            Input::AssembleAndPipe,
        )
        .unwrap_err();
        assert!(err.to_string().contains("bitcode encoding failed"), "{err}");
        Ok(())
    }
}
