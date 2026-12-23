#[path = "common/mod.rs"]
mod common;

use cinch::check::StageMode;
use cinch::core::TargetProfile;
use cinch::driver::Mode;

const WEB_RESOURCE_KERNEL_SRC: &str =
    include_str!("../../packages/web/src/web/resource/kernel.cinch");
const WEB_RESOURCE_SPEC_SRC: &str = include_str!("../../packages/web/src/web/resource/spec.cinch");
const WEB_CHANNEL_KERNEL_SRC: &str =
    include_str!("../../packages/web/src/web/channel/kernel.cinch");
const WEB_CHANNEL_SPEC_SRC: &str = include_str!("../../packages/web/src/web/channel/spec.cinch");

// The manifest identifies a refinement by the abstract machine. Ordinary
// properties are keyed by contract name, with the explored state count in
// the result. CINCH_MODEL_FAIL_ON_CAPPED makes truncation a hard error.
fn assert_uncapped_manifest(manifest: &str, contracts: &[(&str, usize)]) {
    let report: serde_json::Value = serde_json::from_str(manifest).expect("valid manifest");
    let rows = report["temporal"]["contracts"]
        .as_array()
        .expect("checked contracts");
    assert_eq!(rows.len(), contracts.len(), "{rows:?}");
    for &(name, states) in contracts {
        let row = rows
            .iter()
            .find(|r| r["contract"] == name)
            .unwrap_or_else(|| panic!("missing contract {name}: {rows:?}"));
        let result = row["result"].as_str().expect("verification result");
        let count = format!("{states} states");
        assert!(
            result == format!("verified across {count}")
                || (result.starts_with("model-checked ")
                    && (result.contains(&format!("({count}; 0 violations)"))
                        || (row["kind"] == "refinement"
                            && result.contains(&format!("({count},"))
                            && result.contains("measure strictly decreasing")))),
            "{name}: {result}"
        );
        assert_ne!(row["capped"], true);
        assert_ne!(row["status"], "failed");
    }
}

#[test]
fn web_resource_kernel_and_spec_uncapped_zero_violations() {
    std::env::set_var("CINCH_MODEL_FAIL_ON_CAPPED", "1");

    let main_src = common::cinch_corpus::source("web_formal_proofs", "resource");
    let dir = common::project(
        "web_resource_formal",
        &[
            ("web/resource/kernel.cinch", WEB_RESOURCE_KERNEL_SRC),
            ("web/resource/spec.cinch", WEB_RESOURCE_SPEC_SRC),
            ("Main.cinch", main_src),
        ],
    );
    let result = common::drive_with_profile(
        Mode::Check,
        StageMode::Refresh,
        &dir,
        "Main.cinch",
        None,
        &TargetProfile::native(),
    );
    assert_eq!(
        result.map_err(|e| e.to_string()),
        Ok(0),
        "Web.Resource.Kernel + Web.Resource.Spec failed formal check"
    );

    let manifest_path = dir.join("build").join("Main.manifest.json");
    let manifest = std::fs::read_to_string(&manifest_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", manifest_path.display()));
    assert_uncapped_manifest(
        &manifest,
        &[
            ("refines_AbstractHttpResource", 95),
            ("noUnsafeMutationWithoutAuth", 95),
            ("safeMethodsNeverMutate", 95),
            ("terminalCoherence", 95),
            ("respondedTerminal", 95),
            ("webResDeadlockFree", 95),
            ("webResCompletes", 95),
        ],
    );

    common::cleanup(&dir);
}

#[test]
fn web_channel_kernel_and_spec_uncapped_zero_violations() {
    std::env::set_var("CINCH_MODEL_FAIL_ON_CAPPED", "1");

    let main_src = common::cinch_corpus::source("web_formal_proofs", "channel");
    let dir = common::project(
        "web_channel_formal",
        &[
            ("web/channel/kernel.cinch", WEB_CHANNEL_KERNEL_SRC),
            ("web/channel/spec.cinch", WEB_CHANNEL_SPEC_SRC),
            ("Main.cinch", main_src),
        ],
    );
    let result = common::drive_with_profile(
        Mode::Check,
        StageMode::Refresh,
        &dir,
        "Main.cinch",
        None,
        &TargetProfile::native(),
    );
    assert_eq!(
        result.map_err(|e| e.to_string()),
        Ok(0),
        "Web.Channel.Kernel + Web.Channel.Spec failed formal check"
    );

    let manifest_path = dir.join("build").join("Main.manifest.json");
    let manifest = std::fs::read_to_string(&manifest_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", manifest_path.display()));
    assert_uncapped_manifest(
        &manifest,
        &[
            ("refines_AbstractChannelConn", 15),
            ("noPushUnlessJoined", 15),
            ("unauthNeverJoined", 15),
            ("closedAbsorbing", 15),
            ("deadlockFree", 15),
            ("closedStable", 15),
            ("eventuallyCloses", 15),
            ("bpDisconnectSafety", 8),
            ("bpDeadlockFree", 8),
            ("bpDisconnectAbsorbing", 8),
            ("bpNeverStaysAboveCap", 8),
        ],
    );

    common::cleanup(&dir);
}

#[test]
fn web_kernel_negative_mutations_fail_compilation() {
    std::env::set_var("CINCH_MODEL_FAIL_ON_CAPPED", "1");

    // Tamper 1: weaken the authorization guard inside the real Web.Resource.Kernel module
    // so unsafe requests bypass 401 rejection.
    let res_auth_guard = "  -- B8: Authorized?\n  else if eq-u8 (res-flag-authorized inp) 0 then\n    res-outcome-pack 401 res-phase-prechecks 0 0";
    let res_auth_tampered = "  -- B8: Authorized? (tampered)\n  else if eq-u8 1 0 then\n    res-outcome-pack 401 res-phase-prechecks 0 0";
    assert!(
        WEB_RESOURCE_KERNEL_SRC.contains(res_auth_guard),
        "expected real Web.Resource.Kernel B8 authorization guard to be present"
    );
    let tampered_res_kernel =
        WEB_RESOURCE_KERNEL_SRC.replacen(res_auth_guard, res_auth_tampered, 1);

    let res_main = common::cinch_corpus::source("web_formal_proofs", "resource");
    let res_dir = common::project(
        "web_resource_tamper",
        &[
            ("web/resource/kernel.cinch", &tampered_res_kernel),
            ("web/resource/spec.cinch", WEB_RESOURCE_SPEC_SRC),
            ("Main.cinch", res_main),
        ],
    );
    let res_check = common::drive_with_profile(
        Mode::Check,
        StageMode::Refresh,
        &res_dir,
        "Main.cinch",
        None,
        &TargetProfile::native(),
    );
    assert!(
        res_check.is_err(),
        "tampering Web.Resource.Kernel auth guard must fail proof / model checking"
    );
    common::cleanup(&res_dir);

    // Tamper 2: remove `&& eq-u8 authed 1` from Web.Channel.Kernel's join guard
    // so unauthenticated connections can transition to `chan-state-joined`.
    let chan_join_guard =
        "if eq-u8 evt chan-evt-join && eq-u8 authed 1 then chan-pack chan-state-joined 1";
    let chan_join_tampered = "if eq-u8 evt chan-evt-join then chan-pack chan-state-joined 1";
    assert!(
        WEB_CHANNEL_KERNEL_SRC.contains(chan_join_guard),
        "expected real Web.Channel.Kernel join auth guard to be present"
    );
    let tampered_chan_kernel =
        WEB_CHANNEL_KERNEL_SRC.replacen(chan_join_guard, chan_join_tampered, 1);

    let chan_main = common::cinch_corpus::source("web_formal_proofs", "channel");
    let chan_dir = common::project(
        "web_channel_tamper",
        &[
            ("web/channel/kernel.cinch", &tampered_chan_kernel),
            ("web/channel/spec.cinch", WEB_CHANNEL_SPEC_SRC),
            ("Main.cinch", chan_main),
        ],
    );
    let chan_check = common::drive_with_profile(
        Mode::Check,
        StageMode::Refresh,
        &chan_dir,
        "Main.cinch",
        None,
        &TargetProfile::native(),
    );
    assert!(
        chan_check.is_err(),
        "tampering Web.Channel.Kernel join auth guard must fail proof / model checking"
    );
    common::cleanup(&chan_dir);
}
