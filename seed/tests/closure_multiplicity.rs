//! Check the compiler's own multiplicity operations. The two machines import
//! production modules, so the state transitions use the shipped functions.
mod common;

use cinch::check::StageMode;
use cinch::core::TargetProfile;
use cinch::driver::{DriverOptions, Mode};
use cinch::types::Mult;
use common::source_frontend::{check_sources, run_source, run_source_io};
use std::fs;

fn case(name: &str) -> &'static str {
    common::cinch_corpus::source("closure_multiplicity", name)
}

fn check_laws(weaken: bool) -> Result<serde_json::Value, String> {
    let dir = common::project("closure_laws", &[("Main.cinch", case("laws"))]);
    if weaken {
        // Modify only the copy resolved for this test project.
        let path = dir.join("cinch/typing/mult.cinch");
        let source = fs::read_to_string(&path).expect("compiler multiplicity rules");
        let guard = case("affine_guard").trim_end();
        assert_eq!(
            source.matches(guard).count(),
            1,
            "mutation must match one guard"
        );
        fs::write(
            path,
            source.replace(guard, case("weakened_guard").trim_end()),
        )
        .unwrap();
    }
    let opts = DriverOptions {
        model_fail_on_capped: true,
        ..Default::default()
    };
    let checked = common::drive_with_profile_opts(
        Mode::Check,
        StageMode::Refresh,
        &dir,
        "Main.cinch",
        None,
        &TargetProfile::native(),
        &opts,
    );
    let result = checked.map(|_| {
        let manifest = fs::read(dir.join("build/Main.manifest.json")).expect("model results");
        let report: serde_json::Value = serde_json::from_slice(&manifest).unwrap();
        report["temporal"]["contracts"].clone()
    });
    common::cleanup(&dir);
    result
}

#[test]
fn compiler_closure_laws() {
    let rows = check_laws(false).expect("closure usage laws");
    let contracts = rows.as_array().expect("checked temporal contracts");
    for (name, states, transitions) in [
        ("capture-sound", 3, 12),
        ("branch-sound", 49, 686),
        ("sequence-sound", 49, 686),
    ] {
        let row = contracts
            .iter()
            .find(|row| row["contract"] == name)
            .unwrap_or_else(|| panic!("missing contract {name}"));
        assert_eq!(row["assumptions"], serde_json::json!([]));
        // The seed reports states. The self-hosted checker also gives edges.
        let verdict = row["result"].as_str().expect("contract verdict");
        assert!(
            verdict == format!("verified across {states} states")
                || (verdict.contains(&format!(" {states} states, {transitions} transitions,"))
                    && verdict.contains("0 violations)")
                    && !verdict.contains("capped")),
            "{name} did not cover the expected graph: {verdict}"
        );
    }
}

#[test]
fn weakening_the_compiler_guard_has_a_counterexample() {
    let error = check_laws(true).expect_err("allowing affine use of a linear capture must fail");
    for detail in [
        "temporal safety violation",
        "capture-sound",
        "capture(UsageOne)",
    ] {
        assert!(
            error.contains(detail),
            "missing {detail} in counterexample: {error}"
        );
    }
}

#[test]
fn seed_runtime_bounds_match_allowed_call_counts() {
    // All runtime bounds distinguish only zero, one, and more than one.
    // Erased arguments add no capture. Flex is an inference placeholder.
    use Mult::{Aff, Many, One, Zero};
    let allowed = |bound| match bound {
        One => [false, true, false],
        Aff => [true, true, false],
        Many => [true, true, true],
        _ => panic!("unexpected runtime bound {bound:?}"),
    };
    for a in [One, Aff, Many] {
        assert_eq!(a.join_runtime(Zero), a);
        for b in [One, Aff, Many] {
            let permits = allowed(a).into_iter().zip(allowed(b));
            assert_eq!(
                a.at_least_as_strict_as(b),
                permits.clone().all(|(x, y)| !x || y),
                "using {b} as {a}"
            );
            for (both, (x, y)) in allowed(a.join_runtime(b)).into_iter().zip(permits) {
                assert_eq!(both, x && y, "capturing {a} and {b}");
            }
        }
    }
}

#[test]
fn an_affine_capture_preserves_an_earlier_linear_callback() {
    assert_eq!(run_source(case("mixed")).unwrap(), 0);
    let error = check_sources(case("mixed_weaken"), "Main.cinch").unwrap_err();
    assert!(error.contains("multiplicity %1"), "{error}");
}

#[test]
fn an_aborting_argument_cannot_strand_a_linear_closure() {
    let error = check_sources(case("abort_early"), "Main.cinch").unwrap_err();
    assert!(error.contains("earlier linear argument"), "{error}");
    let (status, output) = run_source_io(case("abort_after"), b"").unwrap();
    assert_eq!((status, output.as_str()), (0, "released\n"));
}
