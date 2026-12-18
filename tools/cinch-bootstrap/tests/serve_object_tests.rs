//! Exercise the bootstrap's persistent client protocol against an actual Stage 3.
#[allow(dead_code)]
#[path = "support/builtin_cli.rs"]
mod support;

use cinch_bootstrap::json::{self, Json};
use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};
use support::Suite;

#[test]
fn resident_clients_match_standalone_emission_across_requests() {
    let suite = Suite::new();
    let cases = [
        ("ir", Some(("arrays", "array_test_interfaces")), "ir", 0),
        // A failed read must leave the worker usable for the next client.
        ("missing", None, "ir", 2),
        (
            "interfaces",
            Some((
                "salsa_compiler",
                "cinch_build_default_query_cache_end_to_end",
            )),
            "interfaces",
            0,
        ),
    ];
    let mut requests = Vec::new();
    for (id, fixture, mode, status) in cases {
        let name = format!("{id}.cinch");
        if let Some((group, case)) = fixture {
            suite.source(&name, &suite.fixture(group, case));
        }
        let standalone = format!("standalone-{id}.ll");
        let flag = if mode == "ir" {
            "--emit-ir-only"
        } else {
            "--emit-ir-with-interfaces"
        };
        suite.raw(&[flag, &name, &standalone]).code(status);
        let request = json::obj([
            ("name", Json::Str(name.clone())),
            ("source", Json::Str(name)),
            ("ir", Json::Str(format!("resident-{id}.ll"))),
            ("client", Json::Str(mode.into())),
            ("layers", Json::Array(Vec::new())),
        ]);
        writeln!(requests, "{}", request.to_canonical()).unwrap();
    }
    let mut child = Command::new(&suite.compiler)
        .current_dir(suite.temp.path())
        .args([
            "--serve-object",
            "--interfaces",
            "base.cpk",
            "--objects",
            "objects.json",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(&requests).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let replies = String::from_utf8(output.stdout).unwrap();
    let mut lines = replies.lines();
    assert_eq!(lines.next(), Some("ready"));
    for (id, _, mode, status) in cases {
        let reply = json::parse_unique(lines.next().unwrap()).unwrap();
        assert_eq!(
            reply.get_i64("status"),
            Some(i64::from(status)),
            "{replies}"
        );
        for suffix in ["", ".diagnostics", ".cpk", ".manifest.json"] {
            let path = |prefix| suite.path(&format!("{prefix}-{id}.ll{suffix}"));
            if !path("standalone").exists() {
                assert!(
                    (status != 0 && suffix != ".diagnostics")
                        || (mode == "ir" && matches!(suffix, ".cpk" | ".manifest.json"))
                );
                assert!(!path("resident").exists());
                continue;
            }
            let expected = fs::read(path("standalone")).unwrap();
            let actual = fs::read(path("resident")).unwrap();
            assert!(actual == expected, "{id} output differs for {suffix:?}");
        }
    }
    assert!(lines.next().is_none());
}
