mod common;

use common::{cinch_corpus, external_frontend, source_frontend};

#[test]
fn native_access_borrows_the_cell_and_preserves_ordering() {
    let source = cinch_corpus::source("atomic_lowering", "operations");
    let (code, _, ir) = source_frontend::run_project_with_ir(source).unwrap();
    assert_eq!(code, 42);
    if external_frontend::configured().unwrap().is_none() || !cfg!(target_pointer_width = "64") {
        return;
    }
    let body = ir
        .split("\ndefine ")
        .find(|f| f.contains("atomicFetchAdd") && f.lines().next().unwrap().contains(".bump"))
        .expect("bump worker")
        .split("\n}")
        .next()
        .unwrap();
    let back_edge = body.split("self.loop:").nth(1).expect("tail loop");
    assert!(back_edge.contains("#access"), "{body}");
    assert!(!back_edge.contains("cinch.typed.rc."), "{body}");
    for inst in [
        "load atomic i64, ptr %cell acquire",
        "store atomic i64 %arg1, ptr %cell release",
        "atomicrmw xchg ptr %cell, i64 %arg1 seq_cst",
        "atomicrmw add ptr %cell, i64 %arg1 monotonic, align 8, !tbaa !14",
        "atomicrmw sub ptr %cell, i64 %arg1 acq_rel",
        "atomicrmw or ptr %cell, i64 %arg1 release",
        "atomicrmw xor ptr %cell, i64 %arg1 acquire",
        "atomicrmw and ptr %cell, i64 %arg1 monotonic",
        "cmpxchg ptr %cell, i64 %arg1, i64 %arg2 acq_rel acquire",
        "fence seq_cst",
    ] {
        assert!(ir.contains(inst), "missing {inst}");
    }
}

#[test]
fn invalid_load_order_keeps_runtime_failure() {
    let source = cinch_corpus::source("atomic_lowering", "invalid_order");
    let (code, _, _) = source_frontend::run_project_with_ir(source).unwrap();
    assert_eq!(code, 71);
}

#[test]
fn closed_instance_method_borrows_projected_cell() {
    let source = cinch_corpus::source("atomic_lowering", "closed_method");
    let (code, _, ir) = source_frontend::run_project_with_ir(source).unwrap();
    assert_eq!(code, 42);
    if external_frontend::configured().unwrap().is_none() {
        return;
    }
    let method = ir
        .split("\ndefine ")
        .find(|f| {
            let name = f.lines().next().unwrap();
            name.contains("Step_I64") && name.contains("#b")
        })
        .expect("borrowed method worker")
        .split("\n}")
        .next()
        .unwrap();
    assert!(!method.contains("cinch.typed.rc."), "{method}");
}
