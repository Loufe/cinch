mod common;
#[path = "common/inspection.rs"]
mod inspection;

use common::cinch_corpus::{project_files, source};
use inspection::{Graph, Kind};
use std::time::Instant;

fn project(case: &str, rename: bool) -> (i32, Graph) {
    let mut files = project_files("inspection", source("inspection", "client"));
    let (_, adapter) = files
        .iter_mut()
        .find(|(path, _)| *path == "fixture/adapter.cinch")
        .unwrap();
    *adapter = source("inspection", case);

    // Rename the module as well as both sides of each public call.
    let renamed: Vec<_> = files
        .iter()
        .map(|(path, src)| {
            (
                path.replace("adapt", "relay"),
                src.replace("adapt", "relay")
                    .replace("step", "bump")
                    .replace("make", "bindarg")
                    .replace("offset", "shift"),
            )
        })
        .collect();
    let renamed: Vec<_> = renamed
        .iter()
        .map(|(path, src)| (path.as_str(), src.as_str()))
        .collect();
    let (exit, out, graph) = inspection::run(if rename { &renamed } else { &files }).unwrap();
    assert!(out.is_empty());
    (exit, graph)
}

#[test]
fn separate_semantic_and_cost_controls() {
    let staged = common::external_frontend::configured().unwrap().is_some();
    // Start at the actual IO body, past the runtime startup and force wrapper.
    let root = if staged {
        "cinch.typed.main.lambda1"
    } else {
        "Main.main.lam0"
    };
    for (case, rename, expected_exit) in [
        ("adapter", false, 0),
        ("wrong", false, 1),
        ("hidden", false, 0),
        ("hidden", true, 0),
    ] {
        let (exit, graph) = project(case, rename);
        assert_eq!(exit, expected_exit, "{case} renamed={rename}");
        let findings = graph.inspect(root).unwrap();

        // The seed inlines the provider and eliminates this partial. The
        // staged module boundary keeps the application and its closure live.
        let expensive = staged && case == "hidden";
        for kind in [Kind::Allocation, Kind::Partial, Kind::Indirect] {
            assert_eq!(
                findings.iter().any(|f| f.kind == kind),
                expensive,
                "{case} renamed={rename} {kind:?}: {findings:#?}"
            );
        }
        // Pin the uninspected boundaries too. In particular a missing provider
        // must never turn a failing cost check into a passing one.
        for f in findings.iter().filter(|f| f.kind == Kind::External) {
            assert!(
                matches!(
                    f.target.as_str(),
                    "cinch_free"
                        | "cinch_frame_release"
                        | "cinch_nat_add"
                        | "llvm.stacksave.p0"
                        | "llvm.stackrestore.p0"
                        | "data/nat.Add_Nat.+"
                        | "data/nat.Eq_Nat.=="
                ),
                "unexpected boundary {f:?}"
            );
        }
        if staged {
            let make = if rename {
                "fixture/provider.bindarg"
            } else {
                "fixture/provider.make"
            };
            assert!(graph
                .inspect(make)
                .unwrap()
                .iter()
                .any(|f| f.kind == Kind::Allocation));
            if expensive {
                let allocation = findings
                    .iter()
                    .find(|f| f.kind == Kind::Allocation)
                    .unwrap();
                assert!(
                    allocation.path.iter().any(|name| name == make),
                    "{allocation:?}"
                );
                eprintln!("{allocation:?}");
            }
        }
        let start = Instant::now();
        for _ in 0..100 {
            std::hint::black_box(graph.inspect(root).unwrap());
        }
        eprintln!(
            "{case} renamed={rename}: {} functions, {:?}/walk",
            graph.names().count(),
            start.elapsed() / 100
        );
    }
}

#[test]
fn follow_only_live_edges_in_the_defining_module() {
    let mut graph = Graph::parse(
        r#"
define void @root(i64 %tag) {
entry:
  switch i64 %tag, label %done [
    i64 1, label %loop
  ]
loop:
  call void @"\62ridge"()
  br label %entry
dead:
  call void @__apply()
  br label %done
done:
  ret void
}
define internal void @helper() {
  call void @__apply()
  ret void
}
"#,
    )
    .unwrap();
    assert_eq!(graph.inspect("root").unwrap()[0].kind, Kind::External);
    graph
        .extend(
            r#"
define void @bridge() {
  call void @helper()
  ret void
}
define internal void @helper() {
  %p = tail call ptr @malloc(i64 16)
  call void @root(i64 0)
  ret void
}
"#,
        )
        .unwrap();
    assert!(graph.reenters("root").unwrap());
    assert!(graph
        .inspect_where("root", |_, block| block != "loop")
        .unwrap()
        .is_empty());
    let findings = graph.inspect("root").unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].kind, Kind::Allocation);
    assert_eq!(findings[0].path, ["root", "bridge", "[1]helper"]);
}

#[test]
fn distinguish_callees_from_arguments_and_reject_missing_evidence() {
    let graph = Graph::parse(
        r#"
define void @worker(ptr %f) {
live:
  call void %f(ptr @malloc)
  call void @__apply(ptr %f)
  ret void
}
"#,
    )
    .unwrap();
    let findings = graph.inspect("worker").unwrap();
    assert_eq!(findings.len(), 2);
    assert_eq!(findings[0].kind, Kind::Indirect);
    assert_eq!(findings[0].block, "live");
    assert_eq!(findings[0].line, "call void %f(ptr @malloc)");
    assert_eq!(findings[1].kind, Kind::Partial);
    assert!(graph.inspect("missing").is_err());
    assert!(Graph::parse("define void @worker() {\n br label %absent\n}").is_err());
    assert!(Graph::parse("define void @worker() {\n indirectbr ptr %f, []\n}").is_err());
}
