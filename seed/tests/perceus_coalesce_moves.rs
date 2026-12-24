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
            t.starts_with("call void @cinch.typed.rc.dup") && t.contains(".obj")
        })
        .count();
    let drops = fn_ir
        .lines()
        .filter(|l| {
            let t = l.trim_start();
            t.starts_with("call void @cinch.typed.rc.drop") && t.contains(".obj")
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

    // Nested constructor let-move: `s` moves into `Leaf s` inside `Node (Leaf s) owned-t`
    // with 0 total RC operations (neither `.obj` nor `.leaf`).
    let borrow_move = fn_block(&ir, "Main.borrow$2dthen$2dmove#b\"");
    assert_eq!(
        count_rc_ops(borrow_move),
        (0, 0),
        "borrow-then-move#b should move both `s` (nested into Leaf) and `owned-t` with 0 total RC ops:\n{borrow_move}"
    );

    // Multi-increment batching (`CoalesceRC`): `Triple t t t` batches 2 retains into 1 `dup.obj.n(..., i64 2)`.
    let share_three = fn_block(&ir, "Main.share$2dthree$2dways\"");
    assert!(
        share_three.contains("@cinch.typed.rc.dup.obj.n(i64 %arg0, i64 2)"),
        "share-three-ways should batch two retains into one dup.obj.n(..., 2):\n{share_three}"
    );
    assert_eq!(
        count_rc_ops(share_three),
        (1, 0),
        "share-three-ways should emit exactly 1 batched dup.obj.n and 0 drops:\n{share_three}"
    );

    // Perceus `if`-branch pushdown: `let t = build-tree n in if flag then flip-tree t else Leaf 0`
    // moves `t` into `flip-tree` with 0 dups (preserving rc == 1 reuse) and drops `t` only on `False`.
    let branch_push = fn_block(&ir, "Main.branch$2dpushdown$2dreuse\"");
    let (bp_dups, bp_drops) = count_obj_rc_ops(branch_push);
    assert_eq!(
        (bp_dups, bp_drops),
        (0, 1),
        "branch-pushdown-reuse should emit 0 dups and 1 early else-branch drop:\n{branch_push}"
    );

    // Perceus field ownership moves on `#csr` unboxed sum returns.
    let consume_built = fn_block(&ir, "Main.consume$2dbuilt\"");
    assert_eq!(
        count_obj_rc_ops(consume_built),
        (0, 0),
        "consume-built should move #csr-extracted subtrees directly into flip-tree with 0 .obj RC ops:\n{consume_built}"
    );

    // Recursive `compute-returns-unique`: `build-rtree` returns a statically unique 3-variant ADT,
    // so `reuse-unique-rtree` elides `@cinch.typed.rc.unique` completely.
    let reuse_rtree = fn_block(&ir, "Main.reuse$2dunique$2drtree\"");
    assert!(
        !reuse_rtree.contains("@cinch.typed.rc.unique("),
        "reuse-unique-rtree should statically elide @cinch.typed.rc.unique via recursive returns-unique:\n{reuse_rtree}"
    );

    // Linear `%1` ADT non-escaping frame guard: `make-and-flip-lin` must not stack-allocate `%fslot`.
    let make_lin = fn_block(&ir, "Main.make$2dand$2dflip$2dlin");
    assert!(
        !make_lin.contains("%fslot"),
        "make-and-flip-lin must not stack-allocate %1 LinPair passed to an owned unchecked-reuse callee:\n{make_lin}"
    );

    let main_fn = fn_block(&ir, "@\"cinch.typed.main\"");
    let (main_dups, _) = count_rc_ops(main_fn);
    assert_eq!(
        main_dups, 0,
        "main should move linear bindings without bumping RC:\n{main_fn}"
    );
}
