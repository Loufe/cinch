mod common;

use common::cinch_corpus;
use common::external_frontend;
use common::source_frontend::{emit_ir, run_source};

fn fn_block<'a>(ir: &'a str, needle: &str) -> &'a str {
    let mut offset = 0usize;
    let start = ir
        .lines()
        .find_map(|line| {
            let line_start = offset;
            offset += line.len() + 1;
            if line.starts_with("define ") && line.contains(needle) {
                Some(line_start)
            } else {
                None
            }
        })
        .unwrap_or_else(|| panic!("missing function {needle} in IR"));
    let body = &ir[start..];
    let end = body
        .find("\n}\n")
        .map(|i| i + 3)
        .unwrap_or(body.len());
    &body[..end]
}

fn count_rc_ops(fn_ir: &str) -> (usize, usize) {
    let dups = fn_ir
        .lines()
        .filter(|l| l.trim_start().starts_with("call void @cinch.typed.rc.dup"))
        .count();
    let drops = fn_ir
        .lines()
        .filter(|l| l.trim_start().starts_with("call void @cinch.typed.rc.drop"))
        .count();
    (dups, drops)
}

fn count_obj_rc_ops(fn_ir: &str) -> (usize, usize) {
    let dups = fn_ir
        .lines()
        .filter(|l| {
            let t = l.trim_start();
            t.starts_with("call void @cinch.typed.rc.dup") && t.contains(".obj(")
        })
        .count();
    let drops = fn_ir
        .lines()
        .filter(|l| {
            let t = l.trim_start();
            t.starts_with("call void @cinch.typed.rc.drop") && t.contains(".obj(")
        })
        .count();
    (dups, drops)
}

#[test]
fn perceus_moves_and_coalesce_run_parity() {
    let src = cinch_corpus::source("perceus_coalesce_moves", "moves_and_coalesce");
    let code = run_source(src).expect("run moves_and_coalesce");
    assert_eq!(code, 0, "expected checksum exit 0, got {code}");
}

#[test]
fn stage3_ir_eliminates_last_use_let_and_ctor_dups() {
    if external_frontend::configured()
        .expect("external frontend check")
        .is_none()
    {
        // Rust seed is unchanged in this feature lane; Stage 3 verifies IR parity.
        return;
    }

    let src = cinch_corpus::source("perceus_coalesce_moves", "moves_and_coalesce");
    let ir = emit_ir(src).expect("emit IR");

    let build_pe = fn_block(&ir, "Main.build$2dtree$pe");
    assert_eq!(
        count_rc_ops(build_pe),
        (0, 0),
        "build-tree specialized body should move subtrees directly:\n{build_pe}"
    );

    let pass_through = fn_block(&ir, "Main.pass$2dthrough\"");
    assert_eq!(
        count_rc_ops(pass_through),
        (0, 0),
        "pass-through should move both owned parameters directly:\n{pass_through}"
    );

    let wrap_pair = fn_block(&ir, "Main.wrap$2dpair\"");
    assert_eq!(
        count_rc_ops(wrap_pair),
        (0, 0),
        "wrap-pair should move ys into tuple and zs directly:\n{wrap_pair}"
    );

    let triple_let = fn_block(&ir, "Main.triple$2dlet\"");
    assert_eq!(
        count_obj_rc_ops(triple_let),
        (0, 0),
        "triple-let should move all 3 subtree bindings directly with 0 .obj RC ops:\n{triple_let}"
    );

    let borrow_move = fn_block(&ir, "Main.borrow$2dthen$2dmove#b\"");
    assert_eq!(
        count_obj_rc_ops(borrow_move),
        (0, 0),
        "borrow-then-move#b should move owned-t directly with 0 .obj RC ops:\n{borrow_move}"
    );

    let main_fn = fn_block(&ir, "@\"cinch.typed.main\"");
    let (main_dups, _) = count_rc_ops(main_fn);
    assert_eq!(
        main_dups, 0,
        "main should move t1 and t2 linearly without bumping RC:\n{main_fn}"
    );
}
