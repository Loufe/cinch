//! Exact raw-byte offsets, broad-word lane masks and borrowed backing owners.
mod common;
use cinch::driver::Mode;
use serde_json::Value;

/// Runtime consumers compare actual public operations with independent exact offsets and counts.
const HELPERS: &str = include_str!("fixtures/byte-search-consumer.cinchpart");
/// The implementation is source-distributed and preserves the embedded buffer representation.
const SEARCH: &str = include_str!("../../packages/stdlib/data/bytes/search.cinch");

/// Read independently generated reference observations without requiring the SDK at test time.
fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/byte-search-vectors.json")).unwrap()
}

/// Build a complete consumer with bounded source batches.
fn consumer(checks: &[String], width: usize) -> String {
    let mut source = HELPERS.to_owned();
    let mut names = Vec::new();
    for (i, batch) in checks.chunks(width).enumerate() {
        source.push_str(&common::cinch_corpus::fill(&common::cinch_corpus::source("lib_byte_search", "consumer"), &[("_n_i", &(i).to_string())]));
        source.push_str(
            &batch
                .iter()
                .map(|value| format!("    ({value})"))
                .collect::<Vec<_>>()
                .join(",\n"),
        );
        source.push_str("\n    ]\n");
        names.push(format!("checks{i} ()"));
    }
    let mut dispatch = "False".to_owned();
    for (i, name) in names.iter().enumerate().rev() {
        dispatch = format!("if batch == \"{i}\" then {name} else {dispatch}");
    }
    source.push_str(&common::cinch_corpus::fill(&common::cinch_corpus::source("lib_byte_search", "consumer_2"), &[("_n_dispatch", &(dispatch).to_string())]));

    source
}

/// Compile the selected frontend or an explicit Rust O2 ownership probe and check both reclamation modes.
fn run(checks: Vec<String>, optimized: bool) {
    let directory = tempfile::tempdir().unwrap();
    let supplied_by_library = !optimized
        && std::env::var_os("CINCH_TEST_INTERFACES").is_some_and(|interfaces| {
            common::external_frontend::validate_interfaces(std::path::Path::new(&interfaces))
                .expect("selected base interfaces")
                .contains("data/bytes/search")
        });
    if !supplied_by_library {
        let search_path = directory.path().join("data/bytes/search.cinch");
        std::fs::create_dir_all(search_path.parent().unwrap()).unwrap();
        std::fs::write(&search_path, SEARCH).unwrap();
    }
    let input = directory.path().join("Main.cinch");
    let width = if checks.iter().any(|check| check.contains("owners-case")) {
        1
    } else {
        64
    };
    std::fs::write(&input, consumer(&checks, width)).unwrap();
    let exe = directory.path().join("consumer");
    let profile = cinch::core::TargetProfile {
        reclaim: true,
        rc_debug: true,
        ..cinch::core::TargetProfile::native()
    };
    if optimized {
        let (entry, output, profile) = (input.clone(), exe.clone(), profile.clone());
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(move || {
                cinch::driver::driver_with_profile_opts(
                    Mode::Build,
                    cinch::check::StageMode::Refresh,
                    &entry,
                    Some(&output),
                    &profile,
                    &cinch::driver::DriverOptions {
                        opt_level: Some(2),
                        ..Default::default()
                    },
                )
            })
            .unwrap()
            .join()
            .unwrap()
            .unwrap();
    } else {
        common::drive_with_profile(
            Mode::Build,
            cinch::check::StageMode::Refresh,
            directory.path(),
            "Main.cinch",
            Some(exe.clone()),
            &profile,
        )
        .unwrap();
    }
    for debug in [false, true] {
        for batch in 0..checks.len().div_ceil(width) {
            let output = std::process::Command::new(&exe)
                .arg(batch.to_string())
                .env("CINCH_RC_DEBUG", if debug { "1" } else { "0" })
                .env("CINCH_LEAK_CHECK", "1")
                .env("CINCH_HEAP_LIMIT", if debug { "256M" } else { "32M" })
                .env("CINCH_STACK_SIZE", "8M")
                .output()
                .unwrap();
            assert_eq!(
                output.status.code(),
                Some(0),
                "debug={debug}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(String::from_utf8_lossy(&output.stderr).contains("leaked=0"));
        }
    }
}

/// Every byte value and complete-word fringe matches independent first/last/count observations.
#[test]
fn exact_byte_queries_match_independent_offsets_and_counts() {
    let f = fixture();
    run(
        f["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                format!(
                    "search-case {} {} {} ({}) ({}) {}",
                    r["mode"], r["size"], r["needle"], r["first"], r["last"], r["count"]
                )
            })
            .collect(),
        false,
    );
}

/// The final substring window agrees with an independent scalar scan.
#[test]
fn substring_final_window_agrees_with_scalar() {
    let source = common::cinch_corpus::source("lib_byte_search", "substring_final_window");
    assert_eq!(common::source_frontend::run_source(&source).unwrap(), 0);
}

/// Bulk reductions count every lane and hand off correctly at block boundaries.
#[test]
fn exact_byte_count_crosses_bulk_boundaries() {
    let mut cases = Vec::new();
    for size in [63, 64, 65, 79, 80, 81, 127, 128, 129, 255, 256, 257, 1025] {
        cases.push(format!("search-case 1 {size} 255 0 ({}) {size}", size - 1));
        cases.push(format!("search-case 1 {size} 254 (-1) (-1) 0"));
        let hits: Vec<_> = (0..size).filter(|i| (i * 37 + 11) % 256 == 128).collect();
        let first = hits.first().copied().unwrap_or(-1);
        let last = hits.last().copied().unwrap_or(-1);
        cases.push(format!(
            "search-case 2 {size} 128 ({first}) ({last}) {}",
            hits.len()
        ));
    }
    run(cases, false);
}

/// Temporary inputs remain owned until all complete-word and fringe loads finish.
#[test]
fn exact_byte_queries_retain_temporary_backing_owners() {
    run(vec!["owners-case ()".into(); 10], false);
}

/// Optimized raw scans retain backing owners through repeated sixteen-kibibyte-plus-one pipelines.
#[test]
fn rust_exact_byte_queries_optimized_temporary_owners() {
    run(vec!["owners-case ()".into(); 10], true);
}

/// Actual raw loads and portable 16-byte SIMD scans compile for portable and big-endian object profiles.
#[test]
fn byte_search_kernels_compile_for_wasm_arm_and_big_endian_targets() {
    let directory = tempfile::tempdir().unwrap();
    let kernels = [
        SEARCH,
        common::cinch_corpus::source("lib_byte_search", "byte_search_kernels_compile_for_wasm_arm_and_big_endian_targets"),
    ]
    .join("\n");
    for (triple, arch, endian) in [
        ("wasm32-unknown-unknown", "wasm32", "little"),
        ("aarch64-unknown-linux-gnu", "aarch64", "little"),
        ("powerpc64-unknown-linux-gnu", "powerpc64", "big"),
    ] {
        let profile = cinch::driver::target_profile(&cinch::driver::DriverOptions {
            target: Some(triple.into()),
            ..Default::default()
        })
        .unwrap_or_else(|_| {
            assert_eq!(arch, "powerpc64");
            let mut profile = cinch::core::TargetProfile::native();
            profile.triple = triple.into();
            profile.arch = arch.into();
            profile.endian = endian.into();
            profile
        });
        let source = kernels.clone();
        let ir = std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(move || {
                let program = cinch::driver::check_sources_profile(
                    &source,
                    "byte-search-kernels.cinch",
                    &profile,
                )?;
                cinch::codegen::emit_for(&profile, &program)
            })
            .unwrap()
            .join()
            .unwrap()
            .unwrap();
        assert!(ir.contains("load i128"), "{triple}: missing wide block load");
        assert!(
            ir.contains("icmp eq <16 x i8>"),
            "{triple}: missing SIMD byte compare"
        );
        assert!(
            ir.contains("bitcast <16 x i1>"),
            "{triple}: missing SIMD movemask"
        );
        assert!(
            ir.contains("@llvm.cttz.i32"),
            "{triple}: missing trailing-zeros scan"
        );
        assert!(
            ir.contains("@llvm.ctlz.i32"),
            "{triple}: missing leading-zeros scan"
        );
        assert!(
            ir.contains("@llvm.ctpop.i32"),
            "{triple}: missing lane popcount"
        );
        if endian == "big" {
            assert!(
                ir.contains("@llvm.bswap.i128"),
                "{triple}: missing big-endian 128-bit swap"
            );
        }
        let path = directory.path().join(format!("{arch}.ll"));
        std::fs::write(&path, ir).unwrap();
        let output = std::process::Command::new(
            std::env::var("CINCH_CLANG").unwrap_or_else(|_| "clang".into()),
        )
        .args(["-target", triple, "-O2", "-c", "-x", "ir"])
        .arg(&path)
        .arg("-o")
        .arg(path.with_extension("o"))
        .output()
        .unwrap();
        assert!(
            output.status.success(),
            "{triple}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

/// All new implementation declarations have canonical owned documentation.
#[test]
fn byte_search_declarations_have_canonical_documentation() {
    let parsed = common::stage3_cli::doc_extract(SEARCH, Some("Data.Bytes.Search"), "Data.Bytes.Search")
    .unwrap();
    assert!(parsed.doc.is_some());
    assert!(parsed.diagnostics.is_empty());
    assert!(parsed.orphans.is_empty());
    let mut declarations = Vec::new();
    common::stage3_cli::doc_flatten(&parsed.declarations, &mut declarations);
    for declaration in declarations {
        let doc = declaration
            .doc
            .as_ref()
            .unwrap_or_else(|| panic!("missing docs: {}", declaration.id));
        assert!(!doc.legacy);
        let text = doc.markdown.to_lowercase();
        assert!(!text.contains("golang") && !text.contains("go's") && !text.contains("go "));
    }
}
