//! Compile independent LLVM modules in one process when the Apple driver
//! supports it. Keep the same per-shard cache keys and completion events.
use super::*;
use std::sync::OnceLock;

pub(super) type BatchCommand = Arc<OnceLock<Option<Vec<String>>>>;

pub(super) struct ObjectTask {
    pub unit: ObjectUnit,
    pub shard: PathBuf,
    pub target: PathBuf,
    pub digest: Option<String>,
    pub config: Arc<Config>,
    pub cache: Arc<ObjectCache>,
    pub tx: mpsc::Sender<Event>,
}

type Outcome = Result<(bool, Option<String>, u64, sys::ProcUsage), String>;

impl ObjectTask {
    fn lookup(&self) -> Result<(bool, Option<PathBuf>), String> {
        let entry = self
            .config
            .object_key_flags
            .as_deref()
            .map(|flags| match &self.digest {
                Some(hash) => Ok(self.cache.key_for_digest(hash, flags)),
                None => self.cache.shard_key(&self.shard, flags),
            })
            .transpose()?;
        // A previous hit can still be hardlinked to a cache entry.
        remove(&self.target)?;
        if let Some(path) = entry.as_ref().filter(|path| path.is_file()) {
            if fs::hard_link(path, &self.target).is_err() {
                io(fs::copy(path, &self.target))?;
            }
            shared_cache::touch_mtime(path);
            return Ok((true, entry));
        }
        Ok((false, entry))
    }

    fn send(self, result: Outcome) {
        let _ = self.tx.send(Event::Object(self.unit, result));
    }

    fn compile(&self) -> Result<(u64, sys::ProcUsage), String> {
        let mut argv = self.config.object_command.clone();
        let cwd = self.shard.parent().unwrap();
        let arg = |p: &Path| match self.unit {
            ObjectUnit::Entry => path_str(p.strip_prefix(cwd).unwrap_or(p)),
            ObjectUnit::Shard(..) => path_str(p),
        };
        argv.extend([
            "-c".into(),
            arg(&self.shard),
            "-o".into(),
            arg(&self.target),
        ]);
        let (code, log, usage) = capture_measured(&argv, cwd, None)?;
        if code != 0 {
            return Err(format!(
                "clang refused {}:\n{}",
                self.shard.display(),
                tail(&log, 2000)
            ));
        }
        Ok((count_pgo_mismatch_warnings(&log), usage))
    }

    fn publish(&self, entry: Option<PathBuf>, stats: (u64, sys::ProcUsage)) -> Outcome {
        static STORE: Mutex<()> = Mutex::new(());
        if let Some(path) = &entry {
            let _guard = STORE.lock().map_err(|e| e.to_string())?;
            self.cache.store(path, &self.target)?;
        }
        Ok((false, entry.map(entry_name), stats.0, stats.1))
    }
}

fn entry_name(entry: PathBuf) -> String {
    entry.file_name().unwrap().to_string_lossy().into_owned()
}

pub(super) fn can_batch(config: &Config) -> bool {
    cfg!(target_os = "macos")
        && config.clang == "/usr/bin/clang"
        && config.object_command[0] != config.clang
        && config.clang_flags.iter().all(|f| {
            crate::pgo::USE_FLAGS.contains(&f.as_str())
                || f.strip_prefix("-fprofile-use=")
                    .is_some_and(|p| Path::new(p).is_absolute())
        })
}

// Ask the selected driver for its own target, SDK, CPU, LLVM and PGO options.
// Only remove arguments tied to the individual input/output paths.
fn probe(command: &[String], shard: &Path) -> Option<Vec<String>> {
    let output = Command::new(&command[0])
        .args(&command[1..])
        .args(["-###", "-c"])
        .arg(shard)
        .args(["-o", "probe.o"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let log = std::str::from_utf8(&output.stderr).ok()?;
    let mut lines = log.lines().filter(|l| l.contains("\"-cc1\""));
    let mut args = sys::shlex_split(lines.next()?).ok()?;
    if lines.next().is_some()
        || args.first()? != &command[0]
        || args.get(1)? != "-cc1"
        || !args.iter().any(|a| a == "-emit-obj")
        || args.pop()? != shard.to_str()?
        || !args.ends_with(&["-x".into(), "ir".into()])
    {
        return None;
    }
    for (flag, value) in [
        ("-o", "probe.o"),
        ("-main-file-name", shard.file_name()?.to_str()?),
    ] {
        let i = args.iter().position(|a| a == flag)?;
        if args.get(i + 1)? != value {
            return None;
        }
        args.drain(i..=i + 1);
    }
    Some(args)
}

fn batch(tasks: &[(ObjectTask, Option<PathBuf>)]) -> Option<(u64, sys::ProcUsage)> {
    if tasks.len() < 2 {
        return None;
    }
    let first = &tasks[0].0;
    let config = &first.config;
    let argv = config
        .batch_command
        .get_or_init(|| probe(&config.object_command, &first.shard))
        .as_ref()?
        .clone();
    let files: Vec<_> = tasks
        .iter()
        .map(|(task, _)| (task.shard.as_path(), task.target.as_path()))
        .collect();
    compile_batch(argv, &config.out, &files)
}

fn compile_batch(
    mut argv: Vec<String>,
    out: &Path,
    files: &[(&Path, &Path)],
) -> Option<(u64, sys::ProcUsage)> {
    // cc1 writes next to each input. Isolate the outputs so a failed batch
    // cannot publish a partial object or overwrite another backend's files.
    let tmp = sys::TempDir::new_in(out, "cc1-").ok()?;
    let root = tmp.path().canonicalize().ok()?;
    let mut outputs = Vec::new();
    for (i, (shard, _)) in files.iter().enumerate() {
        let dir = root.join(i.to_string());
        fs::create_dir(&dir).ok()?;
        let input = dir.join(shard.file_name()?);
        fs::hard_link(shard, &input).ok()?;
        argv.push(path_str(&input));
        outputs.push(input.with_extension("o"));
    }
    let (code, log, usage) = capture_measured(&argv, &root, None).ok()?;
    if code != 0 || !outputs.iter().all(|p| p.is_file()) {
        return None;
    }
    for (path, (_, target)) in outputs.iter().zip(files) {
        fs::rename(path, target).ok()?;
    }
    Some((count_pgo_mismatch_warnings(&log), usage))
}

pub(super) fn run(tasks: Vec<ObjectTask>) {
    let mut misses = Vec::new();
    for task in tasks {
        match task.lookup() {
            Err(e) => task.send(Err(e)),
            Ok((true, entry)) => {
                task.send(Ok((
                    true,
                    entry.map(entry_name),
                    0,
                    sys::ProcUsage::default(),
                )));
            }
            Ok((false, entry)) => misses.push((task, entry)),
        }
    }
    let mut combined = batch(&misses);
    let batched = combined.is_some();
    for (task, entry) in misses {
        // Attribute the subprocess totals once. Retry independently on
        // failure to retain ordinary per-module diagnostics.
        let stats = if batched {
            Ok(combined.take().unwrap_or_default())
        } else {
            task.compile()
        };
        let result = stats.and_then(|s| task.publish(entry, s));
        task.send(result);
    }
}

#[cfg(all(test, target_os = "macos"))]
#[test]
fn apple_batch_preserves_objects_with_repeated_input_names_and_isolates_failures() {
    let dir = sys::TempDir::new("batch ir ").unwrap();
    let mut vars: BTreeMap<_, _> = std::env::vars().collect();
    vars.remove("CINCH_CLANG");
    let (driver, extra) = shard_ir::ir_driver("/usr/bin/clang", Some(&vars), &[]);
    let mut command = vec![driver];
    command.extend(object_flags(2, &extra));
    let mut paths = Vec::new();
    for n in 0..3 {
        let folder = dir.path().join(n.to_string());
        fs::create_dir(&folder).unwrap();
        let shard = folder.join("unit.ll");
        fs::write(&shard, format!("define i64 @value() {{ ret i64 {n} }}\n")).unwrap();
        let reference = folder.join("reference.o");
        assert!(Command::new(&command[0])
            .args(&command[1..])
            .arg("-c")
            .arg(&shard)
            .arg("-o")
            .arg(&reference)
            .status()
            .unwrap()
            .success());
        paths.push((shard, folder.join("output.o")));
    }
    let argv = probe(&command, &paths[0].0).unwrap();
    let files: Vec<_> = paths
        .iter()
        .map(|(a, b)| (a.as_path(), b.as_path()))
        .collect();
    compile_batch(argv.clone(), dir.path(), &files).unwrap();
    for (_, target) in &files {
        assert_eq!(
            fs::read(target).unwrap(),
            fs::read(target.with_file_name("reference.o")).unwrap()
        );
        fs::remove_file(target).unwrap();
    }
    fs::write(files[1].0, "invalid IR").unwrap();
    assert!(compile_batch(argv, dir.path(), &files).is_none());
    assert!(files.iter().all(|(_, target)| !target.exists()));
}
