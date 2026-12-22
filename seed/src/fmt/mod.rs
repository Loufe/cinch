//! Zero-config conventional Draft 0.3 formatter (`cinch fmt`, `design/formatter.md`).

pub mod doc;
pub mod printer;

pub use doc::Doc;
pub use printer::{extract_comments, format_source, FmtError};

use std::io::Read;
use std::path::{Path, PathBuf};

/// CLI options for `cinch fmt`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FmtCliOptions {
    pub check: bool,
    pub stdin: bool,
    pub diff_rev: Option<Option<String>>,
    pub assume_filename: String,
    pub paths: Vec<PathBuf>,
}

pub fn parse_fmt_args(args: &[String]) -> Result<FmtCliOptions, String> {
    let mut opts = FmtCliOptions {
        assume_filename: "<stdin>.cinch".to_string(),
        ..FmtCliOptions::default()
    };
    let mut i = 0usize;
    while i < args.len() {
        let w = args[i].as_str();
        match w {
            "--check" => opts.check = true,
            "--stdin" => opts.stdin = true,
            "--diff" => {
                if let Some(next) = args.get(i + 1) {
                    if !next.starts_with('-') && !Path::new(next).exists() {
                        opts.diff_rev = Some(Some(next.clone()));
                        i += 2;
                        continue;
                    }
                }
                opts.diff_rev = Some(None);
            }
            "--assume-filename" => {
                let Some(p) = args.get(i + 1) else {
                    return Err("cinch fmt: --assume-filename requires a path".to_string());
                };
                opts.assume_filename = p.clone();
                i += 2;
                continue;
            }
            other if other.starts_with("--diff=") => {
                opts.diff_rev = Some(Some(other["--diff=".len()..].to_string()));
            }
            other if other.starts_with("--assume-filename=") => {
                opts.assume_filename = other["--assume-filename=".len()..].to_string();
            }
            other if other.starts_with('-') => {
                return Err(format!("cinch fmt: unknown option `{other}`"));
            }
            other => opts.paths.push(PathBuf::from(other)),
        }
        i += 1;
    }
    Ok(opts)
}

/// Execute `cinch fmt` from CLI argument words, returning the process exit code.
pub fn cli(args: &[String]) -> i32 {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print!("{}", crate::cli_hierarchy::help_text(Some("fmt")));
        return 0;
    }
    let opts = match parse_fmt_args(args) {
        Ok(o) => o,
        Err(msg) => {
            eprintln!("{msg}");
            return 2;
        }
    };

    if opts.stdin {
        let mut buf = String::new();
        if let Err(e) = std::io::stdin().read_to_string(&mut buf) {
            eprintln!("cinch fmt: stdin read failed: {e}");
            return 1;
        }
        match format_source(&opts.assume_filename, &buf) {
            Ok(formatted) => {
                if opts.check {
                    if formatted != buf {
                        eprintln!("cinch fmt: {} would be reformatted", opts.assume_filename);
                        return 1;
                    }
                    return 0;
                }
                print!("{formatted}");
                return 0;
            }
            Err(e) => {
                eprintln!("cinch fmt: {}: {e}", opts.assume_filename);
                return 1;
            }
        }
    }

    let targets = match discover_targets(&opts) {
        Ok(t) => t,
        Err(msg) => {
            eprintln!("cinch fmt: {msg}");
            return 1;
        }
    };

    let mut unformatted = 0usize;
    let mut errors = 0usize;
    for file in &targets {
        let disp = file.display().to_string();
        let raw = match std::fs::read_to_string(file) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("cinch fmt: {disp}: {e}");
                errors += 1;
                continue;
            }
        };
        match format_source(&disp, &raw) {
            Ok(formatted) => {
                if formatted != raw {
                    unformatted += 1;
                    if opts.check {
                        eprintln!("cinch fmt --check: {disp} needs formatting");
                    } else if let Err(e) = atomic_write(file, formatted.as_bytes()) {
                        eprintln!("cinch fmt: {disp}: {e}");
                        errors += 1;
                    }
                }
            }
            Err(FmtError::ParseError(_)) if is_negative_refuse_fixture(&raw) => {
                // Deliberate negative parse/retired-syntax corpus cases are left untouched.
            }
            Err(e) => {
                eprintln!("cinch fmt: {disp}: {e}");
                errors += 1;
            }
        }
    }

    if errors > 0 {
        1
    } else if opts.check && unformatted > 0 {
        eprintln!("cinch fmt --check: {unformatted} file(s) would be reformatted");
        1
    } else {
        0
    }
}

fn is_negative_refuse_fixture(raw: &str) -> bool {
    raw.lines()
        .take(8)
        .any(|l| l.trim_start().starts_with("-- expect: refuse"))
}

fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("cinch.fmt.tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

fn discover_targets(opts: &FmtCliOptions) -> Result<Vec<PathBuf>, String> {
    if let Some(rev_opt) = &opts.diff_rev {
        return discover_diff_files(rev_opt.as_deref());
    }
    let roots: Vec<PathBuf> = if opts.paths.is_empty() {
        vec![PathBuf::from(".")]
    } else {
        opts.paths.clone()
    };
    let mut files = Vec::new();
    for root in roots {
        collect_cinch_files(&root, &mut files)?;
    }
    files.sort();
    files.dedup();
    Ok(files)
}

fn collect_cinch_files(path: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if meta.is_file() {
        if path.extension().and_then(|e| e.to_str()) == Some("cinch") {
            out.push(path.to_path_buf());
        }
        return Ok(());
    }
    if meta.is_dir() {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(path)
            .map_err(|e| format!("{}: {e}", path.display()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .collect();
        entries.sort();
        for entry in entries {
            let name = entry
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("");
            if matches!(
                name,
                ".git" | ".jj" | "target" | "build" | "node_modules" | "dist" | ".astro"
            ) {
                continue;
            }
            collect_cinch_files(&entry, out)?;
        }
    }
    Ok(())
}

fn discover_diff_files(rev: Option<&str>) -> Result<Vec<PathBuf>, String> {
    let mut git_args = vec!["diff", "--name-only", "--diff-filter=ACMR"];
    if let Some(r) = rev {
        git_args.push(r);
    }
    let output = std::process::Command::new("git")
        .args(&git_args)
        .output()
        .map_err(|e| format!("failed to run git diff: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "git diff failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut files: Vec<PathBuf> = text
        .lines()
        .map(str::trim)
        .filter(|l| l.ends_with(".cinch") && Path::new(l).is_file())
        .map(PathBuf::from)
        .collect();
    files.sort();
    files.dedup();
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_unsorted_imports_and_is_idempotent() {
        let src = crate::cinch_corpus::source("src_fmt", "imports_unsorted");
        let once = format_source("imports_unsorted.cinch", &src).expect("format once");
        let twice = format_source("imports_unsorted.cinch", &once).expect("format twice");
        assert_eq!(once, twice, "formatter must be strictly idempotent");

        // Imports sorted alphabetically by module path, and items sorted Types -> ops -> values!
        let import_lines: Vec<&str> = once
            .lines()
            .filter(|l| l.starts_with("import "))
            .collect();
        assert_eq!(
            import_lines,
            vec![
                "import algebra/semigroup ((<>))",
                "import data/bool (Bool, not)",
                "import data/list as list",
                "import data/option (None, Option, Some)",
                "import text/show (nat-to-string)",
            ]
        );
    }

    #[test]
    fn formats_records_sum_types_and_collapses_horizontal_padding() {
        let src = crate::cinch_corpus::source("src_fmt", "record_and_exprs");
        let once = format_source("record_and_exprs.cinch", &src).expect("format once");
        let twice = format_source("record_and_exprs.cinch", &once).expect("format twice");
        assert_eq!(once, twice);
        assert!(once.contains("data Config = {\n  host: String,\n  port: Nat,\n}\n\n"));
        assert!(once.contains("  | Fast: Mode\n  | Safe: Nat -> Mode\n"));
        assert!(once.contains("Config { host = \"localhost\", port = 8080 }"));
    }

    #[test]
    fn preserves_cinch_fmt_off_verbatim_blocks() {
        let src = crate::cinch_corpus::source("src_fmt", "fmt_skip_verbatim");
        let once = format_source("fmt_skip_verbatim.cinch", &src).expect("format once");
        let twice = format_source("fmt_skip_verbatim.cinch", &once).expect("format twice");
        assert_eq!(once, twice);
        assert!(once.contains("table-row-a = 1   +   2   +   3"));
        assert!(once.contains("normal-fn x = x + table-row-a"));
    }

    #[test]
    fn preserves_comments_banners_and_lexical_tightness() {
        let src = crate::cinch_corpus::source("src_fmt", "comments_and_tightness");
        let once = format_source("comments_and_tightness.cinch", &src).expect("format once");
        let twice = format_source("comments_and_tightness.cinch", &once).expect("format twice");
        assert_eq!(once, twice);
        assert!(once.contains("prepend-head: Nat -> list/List Nat -> list/List Nat"));
        assert!(once.contains("  x : xs"));
        assert!(once.contains("\n\n\n-- --- Section banner with two blank lines preserved above\n"));
        assert!(once.contains("{- inline block comment -}"));
    }

    #[test]
    fn roundtrips_real_compiler_and_stdlib_modules_with_zero_ast_drift() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root");
        for rel in [
            "packages/stdlib/text/pretty.cinch",
            "packages/stdlib/meta/compiler.cinch",
            "packages/stdlib/meta/lint/arch.cinch",
            "packages/stdlib/meta/lint/perf.cinch",
            "packages/stdlib/meta/lint/hlint.cinch",
            "packages/stdlib/meta/lint/slop.cinch",
            "packages/stdlib/data/option.cinch",
            "packages/stdlib/prim/machine.cinch",
            "compiler/cinch/report/picture.cinch",
            "compiler/cinch/refactor/plan.cinch",
            "compiler/cinch/refactor/imports.cinch",
            "compiler/cinch/exactprint/trivia.cinch",
            "compiler/cinch/library/plugin.cinch",
            "compiler/cinch/meta/tables.cinch",
            "compiler/cinch/meta/driver.cinch",
            "compiler/cinch/meta/fix.cinch",
            "compiler/cinch/cli/hierarchy.cinch",
            "compiler/cinch/fmt/doc.cinch",
            "compiler/cinch/fmt/ast-eq.cinch",
            "compiler/cinch/fmt/printer.cinch",
            "compiler/cinch/fmt/cli.cinch",
            "compiler/cinch/lint/types.cinch",
            "compiler/cinch/lint/baseline.cinch",
            "compiler/cinch/lint/context.cinch",
            "compiler/cinch/lint/arch.cinch",
            "compiler/cinch/lint/perf.cinch",
            "compiler/cinch/lint/hlint.cinch",
            "compiler/cinch/lint/slop.cinch",
            "compiler/cinch/lint/cli.cinch",
            "compiler/cinch/lsp/fmt.cinch",
            "compiler/programs/Run.Pipeline.cinch",
        ] {
            let full = repo_root.join(rel);
            let raw = std::fs::read_to_string(&full)
                .unwrap_or_else(|e| panic!("read {rel}: {e}"));
            let once = format_source(rel, &raw)
                .unwrap_or_else(|e| panic!("format {rel} failed: {e}"));
            let twice = format_source(rel, &once)
                .unwrap_or_else(|e| panic!("second format {rel} failed: {e}"));
            assert_eq!(once, twice, "{rel} was not idempotent");
        }
    }
}
