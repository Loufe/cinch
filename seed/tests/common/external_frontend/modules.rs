//! Native executable and IR fixtures use the bootstrap module driver with the
//! selected stage, library and runtime. All module bodies come from the
//! fixture's reachable project files, including any test overrides.
use super::{Json, Mode, Request};
use cinch_bootstrap::{
    bootstrap::{self, BootstrapContext},
    module_build::{self, Base, PassOptions},
    pack_interfaces::PackedInterfaces,
    shard_ir::ObjectCache,
};
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
};

pub(super) fn drive(
    dir: &Path,
    entry: &Path,
    out: &Path,
    interfaces: &Path,
    exe: &Path,
    mode: Mode,
    request: &Request,
    sources: Vec<(String, String)>,
    inputs: Vec<Json>,
) -> Result<(i32, String), String> {
    let path = |key| {
        env::var_os(key)
            .map(PathBuf::from)
            .ok_or_else(|| format!("missing {key}"))
    };
    let stage = path("CINCH_TEST_STANDALONE")?;
    let compiler = stage
        .join("cinch")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let cpk = stage
        .join("base.cpk")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if cpk != interfaces {
        return Err("stage and selected interfaces disagree".into());
    }
    let bytes = fs::read(&cpk).map_err(|e| e.to_string())?;
    let meta = PackedInterfaces::parse(&bytes)?.metadata()?;
    let target = meta.get_str("target").ok_or("missing target")?;
    let clang = env::var("CINCH_CLANG").unwrap_or_else(|_| "clang".into());
    let base = Base::from_files(
        target,
        &cpk,
        &path("CINCH_TEST_LIBRARY_OBJECT")?,
        &stage.join("libcinchruntime.a"),
        out,
        &clang,
    )?;
    let ctx = BootstrapContext::from_env();
    let mut files = BTreeMap::new();
    for (relative, body) in sources {
        let name = super::project_module_root(dir, entry, &dir.join(relative));
        if files
            .insert(format!("{name}.cinch"), body.into_bytes())
            .is_some()
        {
            return Err(format!("duplicate module provider: {name}"));
        }
    }
    let graph = module_build::module_graph(files)?;
    let shared = bootstrap::resolve_shared_cache();
    let cache = ObjectCache::new(shared.as_deref().unwrap_or(out).join("shard-cache"), &clang)?;
    let receipt = Json::obj(vec![
        ("compiler", Json::Str(compiler.display().to_string())),
        ("interfaces", Json::Str(cpk.display().to_string())),
        ("entry", Json::Str(entry.display().to_string())),
        ("mode", Json::Str(format!("{mode:?}"))),
        ("driver", Json::Str("module-build".into())),
        ("inputs", Json::Arr(inputs)),
    ]);
    fs::write(out.join("invocation.json"), receipt.to_text()).map_err(|e| e.to_string())?;
    let pass = module_build::run_pass(
        &ctx,
        &compiler,
        out,
        &bootstrap::environment()?,
        &base,
        &graph,
        Arc::new(cache),
        shared.as_deref(),
        &PassOptions {
            jobs: 3,
            opt: 2,
            keep: false,
            publish_interfaces: !request.discard_interfaces,
            clang,
            clang_flags: vec![],
            output_bin: None,
            extra_roots: vec![],
            prebuilt_stage: None,
            compare_modules: None,
            compare_main_ir: None,
            target_triple: None,
            skip_link: mode == Mode::EmitIr,
            link_flags: vec![],
        },
    );
    let id = out.file_name().unwrap().to_string_lossy();
    super::record_invocation(&id, receipt, pass.as_ref().ok().map(|_| 0))?;
    let pass = pass?;
    let copy = |src: &str, dst: PathBuf| {
        fs::copy(out.join(src), &dst).map_err(|e| format!("{src} -> {}: {e}", dst.display()))
    };
    if !request.discard_interfaces {
        let build = dir.join("build");
        fs::create_dir_all(&build).map_err(|e| e.to_string())?;
        copy("compiler.ll.cpk", build.join("Main.cpk"))?;
        copy(
            "modules/Main/main.ll.manifest.json",
            build.join("Main.manifest.json"),
        )?;
    }
    if mode == Mode::EmitIr {
        copy("modules/Main/main.ll", exe.to_owned())?;
        return Ok((0, String::new()));
    }
    fs::copy(&pass.executable, exe).map_err(|e| e.to_string())?;
    if mode == Mode::Build {
        copy("modules/Main/main.ll", exe.with_extension("ll"))?;
        return Ok((0, String::new()));
    }
    let code = Command::new(exe)
        .args(&request.program_args)
        .status()
        .map_err(|e| e.to_string())?
        .code()
        .ok_or("fixture terminated by signal")?;
    Ok((code, String::new()))
}
