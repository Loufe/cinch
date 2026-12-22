//! Consolidated two-level CLI hierarchy and scoped option namespaces
//! (`-C`, `-V`, `-W/-D/-A`, `-Z`) for Cinch (`design/cli-hierarchy.md`).
//!
//! Normalizes structured flags and two-level subcommand aliases into the
//! canonical internal driver arguments while keeping every legacy bootstrap
//! flag working silently.

/// Result of pre-processing raw CLI words before `main.rs` mode dispatch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CliPreAction {
    /// Print help text to stdout and exit 0.
    Help(String),
    /// Print version string to stdout and exit 0.
    Version(String),
    /// Print usage/flag error to stderr and exit 2.
    Error(String),
    /// Proceed with normalized argument vector.
    Normalized(Vec<String>),
}

/// Host triple string for `--version`.
pub fn host_triple() -> &'static str {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        "aarch64-apple-darwin"
    }
    #[cfg(all(target_arch = "x86_64", target_os = "macos"))]
    {
        "x86_64-apple-darwin"
    }
    #[cfg(all(target_arch = "aarch64", target_os = "linux"))]
    {
        "aarch64-unknown-linux-gnu"
    }
    #[cfg(all(target_arch = "x86_64", target_os = "linux"))]
    {
        "x86_64-unknown-linux-gnu"
    }
    #[cfg(not(any(
        all(target_arch = "aarch64", target_os = "macos"),
        all(target_arch = "x86_64", target_os = "macos"),
        all(target_arch = "aarch64", target_os = "linux"),
        all(target_arch = "x86_64", target_os = "linux"),
    )))]
    {
        "unknown-target"
    }
}

/// Formatted version line (`cinch <ver> (<triple>)\n`).
pub fn version_text() -> String {
    format!("cinch {}-seed ({})\n", env!("CARGO_PKG_VERSION"), host_triple())
}

const ROOT_HELP: &str = "\
cinch — compiler and toolchain for the Cinch programming language

Usage:
  cinch [OPTIONS] <COMMAND> [ARGS...]

Daily commands:
  check       Type, effect, ownership, totality, and proof check (-w/--watch, --lint)
  build       Compile packages or files into binaries, libraries, or objects
  run         Compile and run a target (--backend llvm|fast|jit, -w/--watch)
  test        Run unit, property, doc (--doc), meta (--meta), or mutation (--mutate) tests
  bench       Run statistical benchmarks
  fmt         Format Cinch source files conventionally (--check, --diff, --stdin)
  lint        Run architectural (deslop), perf, boundary, idiom (hlint), and slop lints
  fix         Apply verified lint fixes, symbol renames, qualifications, and codemods
  repl        Start an interactive REPL session

Toolchains & introspection:
  pkg         Manage dependencies, lockfiles, and base artifacts (add, install, base-artifact)
  doc         Build, search, lookup, and render documentation (build, search, lookup, render)
  verify      Formal verification & TLA+ models (prims, codegen, model, proof-state, mutate)
  meta        Inspect compile-time relational tables & rules (schema, query, inspect, explain)
  emit        Emit or diff intermediate artifacts (core, ir, object, interfaces, bodies, cxx)
  hotpatch    Inspect, verify, bundle, and roll back live-patchable modules
  lsp         Run the Language Server Protocol server over stdio
  daemon      Manage the resident compiler server (start, status, ping, stop)

Scoped option namespaces:
  -C <k>[=<v>]   Codegen & linking (opt-level, inline, reclaim, stack-alloc, link-obj, shared)
  -V <k>[=<v>]   Verification profile (profile=dev|strict|jpl, prims, deny-todo, proof-cache)
  -W/-D/-A <r>   Lint severity overrides (warn, deny as error, allow/suppress)
  -Z <k>[=<v>]   Internal compiler & bootstrap flags (dump-core, rc-debug, escape-report)
  -O0..-O3       Optimization level shorthand (--release = -O2)
  -j, --jobs <N> Worker thread budget
  -h, --help     Show help ('cinch help <command|-C|-V|-W|-Z>' for topic details)
  -V, --version  Show compiler version
";

/// Render help text for `cinch --help` or `cinch help <topic>`.
pub fn help_text(topic: Option<&str>) -> String {
    match topic {
        None => ROOT_HELP.to_string(),
        Some("verify") => "\
cinch verify — formal verification, SMT/BV proofs, and TLA+ model checking

Usage:
  cinch verify prims [OPTIONS...]
  cinch verify codegen [<file.cinch>] [--module=<M>] [--llvm=<out.ll>]
  cinch verify model <file.cinch> [--json]
  cinch verify proof-state <file.cinch>
  cinch verify mutate <file.cinch> [--fn <name>] [--mutators <a,b>]
"
        .to_string(),
        Some("emit") => "\
cinch emit — emit or diff intermediate compiler representations

Usage:
  cinch emit core <file.cinch> [--stage=checked|solved|owned|lowered] [-o <out.core>]
  cinch emit core-check <file.core>
  cinch emit core-diff <a.core> <b.core>
  cinch emit ir <file.cinch> [--per-module] [-o <out.ll|dir>]
  cinch emit object <library.cinch> [-o <out.o>] [--object-roots <roots.json>]
  cinch emit interfaces <file.cinch> [-o <prefix>]
  cinch emit bodies <file.cinch> [-o <out>]
  cinch emit cxx <command> [OPTIONS...]
"
        .to_string(),
        Some("fmt") => "\
cinch fmt — zero-config conventional Draft 0.3 source formatter

Usage:
  cinch fmt [PATHS...] [--check] [--diff [<rev>]] [--stdin]
"
        .to_string(),
        Some("lint") => "\
cinch lint — architectural (deslop), runtime-hazard, idiom (hlint), and slop linter

Usage:
  cinch lint [PATHS...] [-W <rule>] [-D <rule>] [-A <rule>]
             [--only <packs>] [--ignore <rules>]
             [--baseline [<file>]] [--update-baseline] [--ratchet]
             [--diff <rev>] [--format human|agent|json|sarif] [-w|--watch]
"
        .to_string(),
        Some("fix") => "\
cinch fix — verified automated lint fixes, symbol renames, qualifications, and codemods

Usage:
  cinch fix [PATHS...] [--dry-run] [--suggested] [--rule <code|pack>] [--strict]
  cinch fix rename --module <m> --from <old> --to <new> [--kind <k>] [--owner <T>] [--dry-run]
  cinch fix qualify --module <m> [--alias <a>] [PATHS...] [--dry-run]
  cinch fix imports [PATHS...] [--dry-run]
  cinch fix codemod [<rules.json>] [--plugin <mod>:<entry>|all] [--list-plugins] [--dry-run]
"
        .to_string(),
        Some("daemon") => "\
cinch daemon — manage the resident incremental compiler server

Usage:
  cinch daemon start [--socket <path>]
  cinch daemon status [--socket <path>]
  cinch daemon ping [--socket <path>]
  cinch daemon stop [--socket <path>]
"
        .to_string(),
        Some("-C") | Some("C") | Some("codegen") => "\
cinch -C — codegen, optimization, and linking options

Usage:
  cinch -C <key>[=<value>] <COMMAND> ...

Keys:
  opt-level=0|1|2|3             Optimization level (-O0..-O3)
  inline=on|off|threshold|benefit
  simplifier-iters=<n>          Core simplifier pass cap
  stack-alloc=on|off            Escape-analyzed stack frame allocation
  stack-frame-limit=<bytes>     Maximum stack frame reservation per unit
  reclaim=perceus|none          Reference-count reclamation policy
  unfoldings=emit|consume=<p>|omit
  link-obj=<path>               Link native object or archive
  runtime-archive=<path>        Explicit libcinchruntime.a path
  allow-raw-link=<pkg>          Permit raw linker flags from package
  shared                        Emit shared library
  target-cpu=native|generic     Host ISA specialization
  lowering-scope=local|module|whole
"
        .to_string(),
        Some("-V") | Some("V") => "\
cinch -V — verification profile and proof-checking options

Usage:
  cinch -V <key>[=<value>] <COMMAND> ...

Keys:
  profile=dev|strict|jpl        Select verification profile preset
  prims=default|strict|lax|off  Primitive verification strictness
  deny-todo                     Reject unfinished 'by todo' proof holes
  uncapped-models               Fail if any 'machine' hits its state cap
  proof-cache=<dir>             Content-addressed LRAT proof cache directory
  replay-only                   Verify cached proofs without invoking solvers
"
        .to_string(),
        Some("-W") | Some("W") | Some("lints") => "\
cinch -W / -D / -A — lint severity controls

Usage:
  cinch [-W <pack|code>] [-D <pack|code>] [-A <pack|code>] <check|lint> ...

Packs:
  arch, perf, sql, test, idiom, hlint, slop, warnings
"
        .to_string(),
        Some("-Z") | Some("Z") => "\
cinch -Z — internal compiler, diagnostics, and bootstrap worker options

Usage:
  cinch -Z <key>[=<value>] <COMMAND> ...

Keys:
  dict-calls=direct|indirect    Static dictionary call lowering
  saturate-partial=on|off       One-shot partial application saturation
  late-known-ctor=on|off        Post-inlining constructor case folding
  contify=on|off                Tail-only local continuation join points
  specialise-args=on|off        Known higher-order argument specialization
  escape-report                 Print stack-allocation escape census
  rc-debug                      Out-of-line reference-count assertions
  print-link-plan               Report package link contributions
  dump-core=<stage>             Emit Core IR sidecar (checked|solved|owned|lowered)
  dep-check=interface|source    Package object dependency checking mode
  iface-private=<module>        Private package-ABI module
  query-cache=on|off            Persisted build query cache
  runtime-dispatch=on|off       Multi-versioned ISA runtime dispatch
  worker=ir|stream|object       Internal bootstrap worker loop
"
        .to_string(),
        Some(_) => ROOT_HELP.to_string(),
    }
}

fn expand_codegen_kv(kv: &str, out: &mut Vec<String>) -> Result<(), String> {
    if kv == "shared" || kv == "shared=on" || kv == "shared=true" {
        out.push("--shared".to_string());
        return Ok(());
    }
    let Some((k, v)) = kv.split_once('=') else {
        return Err(format!("cinch: unknown or value-missing -C option `{kv}` (run 'cinch help -C')"));
    };
    match k {
        "opt-level" => {
            out.push("--opt-level".to_string());
            out.push(v.to_string());
        }
        "inline" => match v {
            "off" | "no" | "false" => out.push("--no-inline".to_string()),
            "on" | "yes" | "true" => {}
            "threshold" | "benefit" => {
                out.push("--inline-model".to_string());
                out.push(v.to_string());
            }
            _ => {
                return Err(format!(
                    "cinch: -C inline expects `on`, `off`, `threshold`, or `benefit`, got `{v}`"
                ))
            }
        },
        "simplifier-iters" => {
            out.push("--max-simplifier-iterations".to_string());
            out.push(v.to_string());
        }
        "stack-alloc" => match v {
            "off" | "no" | "false" => out.push("--no-stack-alloc".to_string()),
            "on" | "yes" | "true" => {}
            _ => return Err(format!("cinch: -C stack-alloc expects `on` or `off`, got `{v}`")),
        },
        "stack-frame-limit" => {
            out.push("--stack-frame-limit".to_string());
            out.push(v.to_string());
        }
        "reclaim" => match v {
            "none" | "off" => out.push("--no-reclaim".to_string()),
            "perceus" | "on" => {}
            _ => return Err(format!("cinch: -C reclaim expects `perceus` or `none`, got `{v}`")),
        },
        "unfoldings" => {
            if v == "emit" {
                out.push("--emit-interface-optimisations".to_string());
            } else if v == "omit" {
                out.push("--interface-package-only".to_string());
            } else if let Some(path) = v.strip_prefix("consume=") {
                out.push("--interface-optimisations".to_string());
                out.push(path.to_string());
            } else {
                return Err(format!(
                    "cinch: -C unfoldings expects `emit`, `omit`, or `consume=<path>`, got `{v}`"
                ));
            }
        }
        "link-obj" => {
            out.push("--native-object".to_string());
            out.push(v.to_string());
        }
        "runtime-archive" => {
            out.push("--runtime-archive".to_string());
            out.push(v.to_string());
        }
        "allow-raw-link" => {
            out.push("--allow-raw-link".to_string());
            out.push(v.to_string());
        }
        "target-cpu" => {
            out.push("--target-cpu".to_string());
            out.push(v.to_string());
        }
        "lowering-scope" => {
            out.push("--lowering-scope".to_string());
            out.push(v.to_string());
        }
        _ => return Err(format!("cinch: unknown -C option `{k}` (run 'cinch help -C')")),
    }
    Ok(())
}

fn expand_verify_kv(kv: &str, out: &mut Vec<String>) -> Result<(), String> {
    match kv {
        "deny-todo" => {
            out.push("--deny-todo".to_string());
            return Ok(());
        }
        "uncapped-models" => {
            out.push("--model-fail-on-capped".to_string());
            return Ok(());
        }
        "replay-only" => {
            out.push("--replay-only".to_string());
            return Ok(());
        }
        _ => {}
    }
    let Some((k, v)) = kv.split_once('=') else {
        return Err(format!("cinch: unknown -V option `{kv}` (run 'cinch help -V')"));
    };
    match k {
        "profile" => match v {
            "jpl" => out.push("--jpl".to_string()),
            "strict" => {
                out.push("--prim-verify=strict".to_string());
                out.push("--deny-todo".to_string());
                out.push("--model-fail-on-capped".to_string());
            }
            "dev" => out.push("--prim-verify=default".to_string()),
            _ => {
                return Err(format!(
                    "cinch: -V profile expects `dev`, `strict`, or `jpl`, got `{v}`"
                ))
            }
        },
        "prims" => out.push(format!("--prim-verify={v}")),
        "proof-cache" => out.push(format!("--proof-cache={v}")),
        _ => return Err(format!("cinch: unknown -V option `{k}` (run 'cinch help -V')")),
    }
    Ok(())
}

fn expand_internal_kv(kv: &str, out: &mut Vec<String>) -> Result<(), String> {
    match kv {
        "escape-report" => {
            out.push("--escape-report".to_string());
            return Ok(());
        }
        "print-link-plan" => {
            out.push("--print-link-plan".to_string());
            return Ok(());
        }
        "rc-debug" => {
            // Seed runtime counting debug is env-driven / accepted silently on check.
            return Ok(());
        }
        _ => {}
    }
    let Some((k, v)) = kv.split_once('=') else {
        return Err(format!("cinch: unknown -Z option `{kv}` (run 'cinch help -Z')"));
    };
    match k {
        "dict-calls" => match v {
            "indirect" => out.push("--no-direct-dict-calls".to_string()),
            "direct" => {}
            _ => return Err(format!("cinch: -Z dict-calls expects `direct` or `indirect`, got `{v}`")),
        },
        "saturate-partial" => match v {
            "off" => out.push("--no-saturate-partial".to_string()),
            "on" => {}
            _ => return Err(format!("cinch: -Z saturate-partial expects `on` or `off`, got `{v}`")),
        },
        "late-known-ctor" => match v {
            "off" => out.push("--no-late-known-ctor".to_string()),
            "on" => {}
            _ => return Err(format!("cinch: -Z late-known-ctor expects `on` or `off`, got `{v}`")),
        },
        "contify" => match v {
            "off" => out.push("--no-contify".to_string()),
            "on" => {}
            _ => return Err(format!("cinch: -Z contify expects `on` or `off`, got `{v}`")),
        },
        "specialise-args" => match v {
            "off" => out.push("--no-specialise-arguments".to_string()),
            "on" => {}
            _ => return Err(format!("cinch: -Z specialise-args expects `on` or `off`, got `{v}`")),
        },
        "dump-core" => out.push(format!("--dump-core={v}")),
        "dep-check" => {
            out.push("--dependency-checking".to_string());
            out.push(v.to_string());
        }
        "iface-private" => {
            out.push("--interface-package-private".to_string());
            out.push(v.to_string());
        }
        "query-cache" => match v {
            "off" => out.push("--no-query-cache".to_string()),
            "on" => {}
            _ => return Err(format!("cinch: -Z query-cache expects `on` or `off`, got `{v}`")),
        },
        "runtime-dispatch" => match v {
            "off" => out.push("--no-runtime-dispatch".to_string()),
            "on" => {}
            _ => return Err(format!("cinch: -Z runtime-dispatch expects `on` or `off`, got `{v}`")),
        },
        _ => return Err(format!("cinch: unknown -Z option `{k}` (run 'cinch help -Z')")),
    }
    Ok(())
}

/// Pre-process `std::env::args().skip(1)` for the Rust seed binary.
pub fn preprocess_seed_argv(raw: &[String]) -> CliPreAction {
    match raw {
        [] => return CliPreAction::Error(help_text(None)),
        [flag] if flag == "--help" || flag == "-h" || flag == "help" => {
            return CliPreAction::Help(help_text(None));
        }
        [cmd, topic] if cmd == "help" => {
            return CliPreAction::Help(help_text(Some(topic.as_str())));
        }
        [sub, flag]
            if (flag == "--help" || flag == "-h")
                && matches!(
                    sub.as_str(),
                    "verify" | "emit" | "fmt" | "lint" | "fix" | "daemon"
                ) =>
        {
            return CliPreAction::Help(help_text(Some(sub.as_str())));
        }
        [flag] if flag == "--version" || flag == "version" || flag == "-V" => {
            return CliPreAction::Version(version_text());
        }
        _ => {}
    }

    // Step 1: Expand scoped option namespaces (`-C`, `-O`, `-V`, `-W/-D/-A`, `-Z`)
    // prior to `--`, preserving everything after `--` verbatim.
    let mut expanded: Vec<String> = Vec::with_capacity(raw.len() + 4);
    let mut i = 0;
    let mut backend_override: Option<String> = None;
    while i < raw.len() {
        let w = raw[i].as_str();
        if w == "--" {
            expanded.extend(raw[i..].iter().cloned());
            break;
        }
        if w == "-C" {
            let Some(kv) = raw.get(i + 1) else {
                return CliPreAction::Error("cinch: -C requires <key>[=<value>]\n".to_string());
            };
            if let Err(msg) = expand_codegen_kv(kv, &mut expanded) {
                return CliPreAction::Error(format!("{msg}\n"));
            }
            i += 2;
            continue;
        }
        if let Some(kv) = w.strip_prefix("-C") {
            if !kv.is_empty() && !w.starts_with("--") {
                if let Err(msg) = expand_codegen_kv(kv, &mut expanded) {
                    return CliPreAction::Error(format!("{msg}\n"));
                }
                i += 1;
                continue;
            }
        }
        if matches!(w, "-O0" | "-O1" | "-O2" | "-O3") {
            expanded.push("--opt-level-soft".to_string());
            expanded.push(w[2..].to_string());
            i += 1;
            continue;
        }
        if w == "--release" {
            expanded.push("--opt-level-soft".to_string());
            expanded.push("2".to_string());
            i += 1;
            continue;
        }
        if w == "-V" {
            let Some(kv) = raw.get(i + 1) else {
                return CliPreAction::Error("cinch: -V requires <key>[=<value>]\n".to_string());
            };
            if let Err(msg) = expand_verify_kv(kv, &mut expanded) {
                return CliPreAction::Error(format!("{msg}\n"));
            }
            i += 2;
            continue;
        }
        if let Some(kv) = w.strip_prefix("-V") {
            if !kv.is_empty() && !w.starts_with("--") {
                if let Err(msg) = expand_verify_kv(kv, &mut expanded) {
                    return CliPreAction::Error(format!("{msg}\n"));
                }
                i += 1;
                continue;
            }
        }
        if matches!(w, "-W" | "-D" | "-A") {
            let Some(rule) = raw.get(i + 1) else {
                return CliPreAction::Error(format!("cinch: {w} requires a lint code or pack\n"));
            };
            let long = match w {
                "-W" => "--warn-lint",
                "-D" => "--deny-lint",
                _ => "--allow-lint",
            };
            expanded.push(long.to_string());
            expanded.push(rule.clone());
            i += 2;
            continue;
        }
        if let Some(rule) = w.strip_prefix("-W") {
            if !rule.is_empty() && !w.starts_with("--") {
                expanded.push("--warn-lint".to_string());
                expanded.push(rule.to_string());
                i += 1;
                continue;
            }
        }
        if let Some(rule) = w.strip_prefix("-D") {
            if !rule.is_empty() && !w.starts_with("--") {
                expanded.push("--deny-lint".to_string());
                expanded.push(rule.to_string());
                i += 1;
                continue;
            }
        }
        if let Some(rule) = w.strip_prefix("-A") {
            if !rule.is_empty() && !w.starts_with("--") {
                expanded.push("--allow-lint".to_string());
                expanded.push(rule.to_string());
                i += 1;
                continue;
            }
        }
        if w == "-Z" {
            let Some(kv) = raw.get(i + 1) else {
                return CliPreAction::Error("cinch: -Z requires <key>[=<value>]\n".to_string());
            };
            if let Err(msg) = expand_internal_kv(kv, &mut expanded) {
                return CliPreAction::Error(format!("{msg}\n"));
            }
            i += 2;
            continue;
        }
        if let Some(kv) = w.strip_prefix("-Z") {
            if !kv.is_empty() && !w.starts_with("--") {
                if let Err(msg) = expand_internal_kv(kv, &mut expanded) {
                    return CliPreAction::Error(format!("{msg}\n"));
                }
                i += 1;
                continue;
            }
        }
        if w == "--backend" {
            let Some(b) = raw.get(i + 1) else {
                return CliPreAction::Error("cinch: --backend requires `llvm`, `fast`, or `jit`\n".to_string());
            };
            backend_override = Some(b.clone());
            i += 2;
            continue;
        }
        if let Some(b) = w.strip_prefix("--backend=") {
            backend_override = Some(b.to_string());
            i += 1;
            continue;
        }
        expanded.push(raw[i].clone());
        i += 1;
    }

    // Move any leading global flags placed before the subcommand word (`cinch -V profile=jpl check foo.cinch`)
    // after the subcommand word so `seed`'s `<mode> <flags...>` loop receives them uniformly.
    let sub_idx = find_seed_subcommand_index(&expanded);
    if let Some(idx) = sub_idx {
        if idx > 0 {
            let leading: Vec<String> = expanded.drain(0..idx).collect();
            let insert_at = if matches!(
                expanded.first().map(String::as_str),
                Some("emit" | "pkg")
            ) && expanded.len() >= 2
            {
                2
            } else {
                1
            };
            for (offset, item) in leading.into_iter().enumerate() {
                expanded.insert(insert_at + offset, item);
            }
        }
    }

    // Step 2: Normalize two-level noun-verb subcommands on `seed`.
    match (
        expanded.first().map(String::as_str),
        expanded.get(1).map(String::as_str),
    ) {
        (Some("emit"), Some("ir")) => {
            let mut norm = vec!["emit-ir".to_string()];
            norm.extend(expanded.into_iter().skip(2));
            expanded = norm;
        }
        (Some("emit"), Some("object")) => {
            let mut norm = vec!["emit-object".to_string()];
            norm.extend(expanded.into_iter().skip(2));
            expanded = norm;
        }
        (Some("emit"), Some("core")) => {
            let mut norm = vec!["check".to_string(), "--core-only".to_string()];
            let mut has_stage = false;
            let mut j = 2;
            while j < expanded.len() {
                let arg = &expanded[j];
                if let Some(st) = arg.strip_prefix("--stage=") {
                    norm.push(format!("--dump-core={st}"));
                    has_stage = true;
                } else if arg == "-o" {
                    let Some(path) = expanded.get(j + 1) else {
                        return CliPreAction::Error("cinch emit core: -o needs a path\n".to_string());
                    };
                    norm.push("--core-out".to_string());
                    norm.push(path.clone());
                    j += 1;
                } else {
                    norm.push(arg.clone());
                }
                j += 1;
            }
            if !has_stage {
                norm.insert(2, "--dump-core=lowered".to_string());
            }
            expanded = norm;
        }
        (Some("pkg"), Some("base-artifact")) => {
            let mut norm = vec!["base-artifact".to_string()];
            norm.extend(expanded.into_iter().skip(2));
            expanded = norm;
        }
        _ => {}
    }

    // Step 3: Apply `--backend` selection (`llvm` | `jit`).
    if let Some(backend) = backend_override {
        match (expanded.first().map(String::as_str), backend.as_str()) {
            (_, "llvm") => {}
            (Some("run"), "jit") => {
                expanded[0] = "jit".to_string();
            }
            (_, "fast") => {
                return CliPreAction::Error(
                    "cinch: `--backend fast` requires the self-hosted Stage 3/4 compiler\n"
                        .to_string(),
                );
            }
            (_, other) => {
                return CliPreAction::Error(format!(
                    "cinch: unknown --backend `{other}` (expected `llvm`, `fast`, or `jit`)\n"
                ));
            }
        }
    }

    CliPreAction::Normalized(expanded)
}

fn find_seed_subcommand_index(words: &[String]) -> Option<usize> {
    let valued_flags = [
        "--opt-level",
        "--opt-level-soft",
        "--inline-model",
        "--max-simplifier-iterations",
        "--stack-frame-limit",
        "--interface-optimisations",
        "--native-object",
        "--runtime-archive",
        "--allow-raw-link",
        "--target-cpu",
        "--lowering-scope",
        "--dependency-checking",
        "--interface-package-private",
        "--warn-lint",
        "--deny-lint",
        "--allow-lint",
        "--target",
        "--target-version",
        "--proof-cache",
        "--prim-verify",
        "--format",
        "-o",
    ];
    let mut i = 0;
    while i < words.len() {
        let w = words[i].as_str();
        if w == "--" {
            return None;
        }
        if matches!(
            w,
            "check"
                | "build"
                | "run"
                | "jit"
                | "emit"
                | "emit-ir"
                | "emit-object"
                | "pkg"
                | "base-artifact"
                | "fmt"
                | "lint"
        ) {
            return Some(i);
        }
        if valued_flags.contains(&w) {
            i += 2;
        } else if w.starts_with('-') {
            i += 1;
        } else {
            return None;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vec_s(xs: &[&str]) -> Vec<String> {
        xs.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn help_and_version_follow_cli_contract() {
        match preprocess_seed_argv(&vec_s(&["--help"])) {
            CliPreAction::Help(h) => {
                assert!(h.contains("Usage:"));
                assert!(h.contains("fmt"));
                assert!(h.contains("lint"));
                assert!(h.contains("fix"));
                assert!(h.contains("verify"));
                assert!(h.contains("emit"));
                assert!(h.contains("daemon"));
            }
            other => panic!("expected Help, got {other:?}"),
        }
        match preprocess_seed_argv(&vec_s(&["-V"])) {
            CliPreAction::Version(v) => assert!(v.starts_with("cinch ")),
            other => panic!("expected Version on bare -V, got {other:?}"),
        }
        match preprocess_seed_argv(&vec_s(&["help", "-C"])) {
            CliPreAction::Help(h) => assert!(h.contains("opt-level")),
            other => panic!("expected -C topic help, got {other:?}"),
        }
    }

    #[test]
    fn expands_scoped_namespaces_and_preserves_program_args_after_double_dash() {
        let args = vec_s(&[
            "-V",
            "profile=strict",
            "-C",
            "inline=off",
            "-C",
            "reclaim=none",
            "-Z",
            "escape-report",
            "-D",
            "slop",
            "run",
            "app.cinch",
            "--",
            "-C",
            "untouched",
            "-V",
        ]);
        match preprocess_seed_argv(&args) {
            CliPreAction::Normalized(norm) => {
                assert_eq!(norm[0], "run");
                assert!(norm.contains(&"--prim-verify=strict".to_string()));
                assert!(norm.contains(&"--deny-todo".to_string()));
                assert!(norm.contains(&"--model-fail-on-capped".to_string()));
                assert!(norm.contains(&"--no-inline".to_string()));
                assert!(norm.contains(&"--no-reclaim".to_string()));
                assert!(norm.contains(&"--escape-report".to_string()));
                let dd = norm.iter().position(|w| w == "--").expect("double dash");
                assert_eq!(&norm[dd + 1..], &["-C", "untouched", "-V"]);
            }
            other => panic!("expected Normalized, got {other:?}"),
        }
    }

    #[test]
    fn normalizes_two_level_emit_and_pkg_subcommands() {
        assert_eq!(
            preprocess_seed_argv(&vec_s(&["emit", "ir", "foo.cinch", "-o", "foo.ll"])),
            CliPreAction::Normalized(vec_s(&["emit-ir", "foo.cinch", "-o", "foo.ll"]))
        );
        assert_eq!(
            preprocess_seed_argv(&vec_s(&["pkg", "base-artifact", "--out", "/tmp/base"])),
            CliPreAction::Normalized(vec_s(&["base-artifact", "--out", "/tmp/base"]))
        );
        assert_eq!(
            preprocess_seed_argv(&vec_s(&[
                "emit",
                "core",
                "foo.cinch",
                "--stage=checked",
                "-o",
                "foo.core"
            ])),
            CliPreAction::Normalized(vec_s(&[
                "check",
                "--core-only",
                "foo.cinch",
                "--dump-core=checked",
                "--core-out",
                "foo.core"
            ]))
        );
        assert_eq!(
            preprocess_seed_argv(&vec_s(&["run", "--backend=jit", "foo.cinch"])),
            CliPreAction::Normalized(vec_s(&["jit", "foo.cinch"]))
        );
    }
}
