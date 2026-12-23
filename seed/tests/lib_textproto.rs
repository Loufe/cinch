//! Text protocol framing against independent reference vectors from `tooling/textproto_vectors.go`:
//! canonical header keys, MIME header blocks (with continuations, repeats and malformed lines),
//! status lines, multi-line responses, and dot decoding and encoding.
mod common;

use serde_json::Value;

/// Compile and run checks; the exit status is the first failing check, 200 if none.
fn run(checks: &[String]) {
    let main = common::cinch_corpus::fill(
        common::cinch_corpus::source("lib_textproto", "run"),
        &[
            ("_n_HELPERS", &(helpers_src()).to_string()),
            ("_p0", &(checks.join(",\n    ")).to_string()),
        ],
    );
    let dir = common::project("textproto", &[("Main.cinch", &main)]);
    assert_eq!(common::run(&dir, "Main.cinch"), 200, "the exit status is the first failing check; 200 means every check passed");
    common::cleanup(&dir);
}

/// Hex string of a JSON string value.
fn s(v: &Value) -> String {
    format!("{:?}", v.as_str().unwrap())
}

/// Every reference vector in one run.
#[test]
fn textproto_matches_reference_framing() {
    let f: Value = serde_json::from_str(include_str!("fixtures/textproto-vectors.json")).unwrap();
    let mut checks = Vec::new();
    for pair in f["canonical"].as_array().unwrap() {
        checks.push(format!("canonical-case {} {}", s(&pair[0]), s(&pair[1])));
    }
    for row in f["headers"].as_array().unwrap() {
        let fields = row["fields"].as_array().map(|fs| fs.iter().map(|f| {
            let values = f.as_array().unwrap();
            format!("({}, [{}])", s(&values[0]), values[1..].iter().map(s).collect::<Vec<_>>().join(", "))
        }).collect::<Vec<_>>().join(", ")).unwrap_or_default();
        checks.push(format!("header-case {} {} [{fields}] {}", s(&row["input"]), if row["ok"].as_bool().unwrap() { "True" } else { "False" }, s(&row["rest"])));
    }
    for row in f["codes"].as_array().unwrap() {
        checks.push(format!("code-case {} {} {} {} {} {}", s(&row["input"]), row["expected"], if row["multi"].as_bool().unwrap() { "True" } else { "False" },
            if row["ok"].as_bool().unwrap() { "True" } else { "False" }, row["code"], s(&row["message"])));
    }
    for row in f["dot_reads"].as_array().unwrap() {
        checks.push(format!("dot-read-case {} {} {}", s(&row["input"]), if row["ok"].as_bool().unwrap() { "True" } else { "False" }, s(&row["output"])));
    }
    for row in f["dot_writes"].as_array().unwrap() {
        checks.push(format!("hex (text-proto/dot-encode (input {})) == {}", s(&row["input"]), s(&row["output"])));
    }
    checks.push("header-api ()".into());
    run(&checks);
}

/// Every public and private declaration has canonical module-owned documentation.
#[test]
fn textproto_declarations_have_canonical_documentation() {
    common::assert_documented("Text.TextProto", include_str!("../../packages/stdlib/text/text-proto.cinch"));
}

/// Exhaustively verify `MimeHeaderFramingMachine` and its `AbstractHeaderBodyBoundary` refinement
/// over the live `Text.TextProto` kernel (`should-continue-line`, `step-mime-line`, `mime-next-phase`)
/// strictly uncapped (`model_fail_on_capped = true` / `CINCH_MODEL_FAIL_ON_CAPPED=1`) on both seed and Stage 3.
#[test]
fn mime_header_framing_machine_verifies_uncapped() {
    use cinch::check::StageMode;
    use cinch::core::TargetProfile;
    use cinch::driver::{DriverOptions, Mode};

    let spec = common::cinch_corpus::source("lib_textproto", "mime_header_framing_machine_verifies_uncapped");
    let dir = common::project(
        "textproto_framing_machine",
        &[
            ("text/text-proto.cinch", include_str!("../../packages/stdlib/text/text-proto.cinch")),
            ("Main.cinch", spec),
        ],
    );
    let mut strict_opts = DriverOptions::default();
    strict_opts.model_fail_on_capped = true;
    common::drive_with_profile_opts(
        Mode::Check,
        StageMode::Refresh,
        &dir,
        "Main.cinch",
        None,
        &TargetProfile::native(),
        &strict_opts,
    )
    .expect("MimeHeaderFramingMachine must verify uncapped with zero violations");

    let manifest_path = dir.join("build/Main.manifest.json");
    if manifest_path.exists() {
        let manifest = std::fs::read_to_string(&manifest_path).expect("read Main.manifest.json");
        for needle in [
            "\"contract\":\"noBodyLineEverAbsorbedAsHeader\"",
            "\"contract\":\"donePhaseAbsorbing\"",
            "\"contract\":\"errorPhaseAbsorbing\"",
            "refines MimeHeaderFramingMachine AbstractHeaderBodyBoundary",
            "0 violations",
        ] {
            assert!(
                manifest.contains(needle),
                "expected {needle} in model manifest:\n{manifest}"
            );
        }
        assert!(
            !manifest.contains("CAPPED"),
            "MimeHeaderFramingMachine must never be capped:\n{manifest}"
        );
    }
    common::cleanup(&dir);
}

/// Negative mutation tests verifying that breaking any real framing guard in `Text.TextProto`
/// is statically disproved at compile time (both by attached `by bv_decide` proofs and by
/// `MimeHeaderFramingMachine`).
#[test]
fn textproto_framing_proofs_reject_guard_mutations() {
    let real_src = include_str!("../../packages/stdlib/text/text-proto.cinch");
    let consumer = common::cinch_corpus::source("lib_textproto", "mime_header_framing_machine_verifies_uncapped");

    let mutations: &[(&str, &str, &str)] = &[
        // 1. Reintroduce the reported bug: allow empty lines (`first-len == 0`) to continue!
        (
            "empty-line-continues",
            "gt-i64 first-len 0 && has-next && blank-u8 next-byte",
            "ge-i64 first-len 0 && has-next && blank-u8 next-byte",
        ),
        // 2. Allow blank lines (`line-len == 0`) to fall through `step-mime-line` instead of ending headers!
        (
            "blank-line-falls-through",
            "else if le-i64 line-len 0 then mime-act-done",
            "else if lt-i64 line-len 0 then mime-act-done",
        ),
        // 3. Allow initial header lines starting with whitespace (`mime-phase-start`) to fold!
        (
            "initial-fold-accepted",
            "if eq-u8 phase mime-phase-field then mime-act-continue",
            "if ge-u8 phase mime-phase-start then mime-act-continue",
        ),
        // 4. Allow colon-less non-continuation lines to begin a header field (colon smuggling)!
        (
            "missing-colon-accepted",
            "else if has-colon then mime-act-begin",
            "else if eq-u8 phase phase then mime-act-begin",
        ),
    ];

    for &(tag, from, to) in mutations {
        assert_eq!(
            real_src.matches(from).count(),
            1,
            "{tag}: expected unique live guard `{from}` in text/text-proto.cinch"
        );
        let mutated = real_src.replacen(from, to, 1);
        let dir = common::project(
            &format!("textproto_mut_{tag}"),
            &[
                ("text/text-proto.cinch", &mutated),
                ("Main.cinch", consumer),
            ],
        );
        let err = common::check(&dir, "Main.cinch")
            .expect_err(&format!("{tag}: mutated guard must fail compile-time verification"));
        common::cleanup(&dir);
        assert!(
            err.contains("bv_decide")
                || err.contains("disproved")
                || err.contains("counterexample")
                || err.contains("violation"),
            "{tag}: expected formal proof / model disproof diagnostic, got:\n{err}"
        );
    }
}

/// Checked consumer helpers.
/// End-to-end Stage 3 + Seed execution test covering `Text.TextProto` and `Effect.TextProto`
/// obs-fold blank-line smuggling, continuation-colon smuggling, and zero-reverse-consing codecs.
#[test]
fn textproto_obs_fold_smuggling_runs() {
    let main = common::cinch_corpus::source("lib_textproto", "textproto_obs_fold_smuggling");
    let dir = common::project("textproto_obs_fold", &[("Main.cinch", main)]);
    assert_eq!(common::run(&dir, "Main.cinch"), 0);
    common::cleanup(&dir);
}

fn helpers_src() -> &'static str {
    common::cinch_corpus::source("lib_textproto", "helpers")
}
