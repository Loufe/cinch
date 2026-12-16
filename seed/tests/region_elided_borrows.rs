//! Slice 2: Region-elided non-consuming borrows (`Ref T`, `Mut T`),
//! call-site auto-borrowing without cell boxing, `Mut -> Ref` reborrowing
//! without `Copy`, NLL escaping cursor views, disjoint `#[repr(value)]`
//! sub-place borrows, and path-sensitive loan liveness (`Live -> Borrowed -> Consumed`).
//!
//! Routed 100% through `common::source_frontend` and `common::drive_with_profile`
//! for full parity testing on both the Rust seed and Stage 3 self-hosted compiler.

mod common;

use cinch::check::StageMode;
use cinch::core::TargetProfile;
use cinch::driver::Mode;
use common::source_frontend::{check_sources, run_source};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

fn make_project_dir(tag: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("cinch_borrows_{tag}_{}_{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create project directory");
    dir
}

fn expect_err(name: &str, src: &str, needles_any: &[&str]) {
    match check_sources(src, "<test>") {
        Ok(_) => panic!("{name}: expected compile error matching one of {needles_any:?}, but checked"),
        Err(e) => {
            let msg = e.to_string();
            assert!(
                needles_any.iter().any(|n| msg.contains(n)),
                "{name}: error {msg:?} did not contain any of {needles_any:?}"
            );
        }
    }
}

fn expect_run(name: &str, src: &str, expected: i32) {
    match run_source(src) {
        Ok(code) => assert_eq!(code, expected, "{name}: expected exit {expected}, got {code}"),
        Err(e) => panic!("{name}: compilation/run failed: {e}"),
    }
}

#[test]
fn elided_borrows_desugar_in_params_effects_and_signatures_and_reject_returns_and_data_fields() {
    expect_run(
        "elided-borrows-params-effects-signatures",
        r#"
data %1 Handle
  | MkHandle: Int -> Handle

signature Inspectable a
  inspect-val: Ref a -> Int

instance Inspectable_Handle: Inspectable Handle
  inspect-val h = case h of
    MkHandle n -> copyOut n

#[direct]
effect Audit
  audit-read!: Ref Handle -> [Audit] Int
  audit-touch!: Mut Handle -> Int -> [Audit] Int

with-inspector: Ref Handle -> (Ref Handle -> Int) -> Int
with-inspector h f = f h

close-handle: Handle %1 -> Int
close-handle (MkHandle n) = n

run-test: [Audit] Int
run-test = do
  let h = MkHandle 14
  a <- audit-read! h
  b <- audit-touch! h (with-inspector h inspect-val)
  let c = close-handle h
  pure (a + b + c)

main: Int
main =
  handle run-test with (handler Audit
    return x -> x
    audit-read! h resume k -> k (inspect-val h)
    audit-touch! _ delta resume k -> k delta)
"#,
        42,
    );

    // Reject 1-arg `Ref T` in function return position.
    expect_err(
        "elided-ref-in-return",
        r#"
bad: Int -> Ref Int
bad x = x

main: Int
main = 0
"#,
        &["region-elided", "input parameter", "return"],
    );

    // Reject 1-arg `Mut T` in effectful return position.
    expect_err(
        "elided-mut-in-comp-return",
        r#"
effect E
  op!: Unit -> [E] (Mut Int)

main: Int
main = 0
"#,
        &["region-elided", "input parameter", "return"],
    );

    // Reject 1-arg `Ref T` in `data` constructor field.
    expect_err(
        "elided-ref-in-data-field",
        r#"
data BoxRef
  | MkBoxRef: Ref Int -> BoxRef

main: Int
main = 0
"#,
        &["region-elided", "data", "Region"],
    );

    // Reject 1-arg `Mut T` in `type` alias RHS.
    expect_err(
        "elided-mut-in-type-alias",
        r#"
type BadAlias = Mut Int

main: Int
main = 0
"#,
        &["region-elided", "type", "Region"],
    );
}

#[test]
fn linear_do_pipeline_borrows_ref_and_mut_without_handle_rebinding() {
    expect_run(
        "linear-do-pipeline-unboxed-and-boxed",
        r#"
import data/machine

data %1 Tx
  | MkTx: I64 -> Tx

data TagKind
  | SalesTag
  | OtherTag

data %1 BoxedTx
  | MkBoxedTx: I64 -> TagKind -> BoxedTx

#[direct]
effect Sql
  begin-tx!: I64 -> [Sql] Tx
  exec-tx!: Mut Tx -> I64 -> [Sql] Unit
  commit-tx!: Tx %1 -> [Sql] I64

tx-tag: Ref Tx -> I64
tx-tag r = case r of
  MkTx raw -> copyOut raw

boxed-len: Ref BoxedTx -> I64
boxed-len r = case r of
  MkBoxedTx base kind -> case kind of
    SalesTag -> wrapping-add-i64 (copyOut base) 2
    OtherTag -> copyOut base

touch-boxed!: Mut BoxedTx -> [Sql] Unit
touch-boxed! _ = pure ()

close-boxed: BoxedTx %1 -> I64
close-boxed (MkBoxedTx base _) = base

record-sale!: [Sql] I64
record-sale! = do
  tx <- begin-tx! 10
  exec-tx! tx 5
  let seen = tx-tag tx
  exec-tx! tx 7
  committed <- commit-tx! tx
  let btx = MkBoxedTx 9 SalesTag
  touch-boxed! btx
  let bl = boxed-len btx
  let closed = close-boxed btx
  pure (wrapping-add-i64 (wrapping-add-i64 seen committed) (wrapping-add-i64 bl closed))

main: Int
main =
  handle record-sale! with (handler Sql
    return x -> if eq-i64 x 40 then 52 else 1
    begin-tx! n resume k -> k (MkTx n)
    exec-tx! m _ resume k ->
      let _ = tx-tag m in
      k ()
    commit-tx! tx resume k -> case tx of
      MkTx n -> k n)
"#,
        52,
    );

    // Negative: a non-`#[direct]` (abortable) effect rejects keeping an unguarded
    // `%1` handle live across an effect call (requiring `#[direct]` or `using`/`bracket`).
    expect_err(
        "non-direct-effect-rejects-live-linear-handle-without-using",
        r#"
data %1 Tx
  | MkTx: Int -> Tx

effect AbortableSql
  begin-tx!: Int -> [AbortableSql] Tx
  exec-tx!: Mut Tx -> [AbortableSql] Unit
  commit-tx!: Tx %1 -> [AbortableSql] Int

bad!: [AbortableSql] Int
bad! = do
  tx <- begin-tx! 1
  exec-tx! tx
  commit-tx! tx

main: Int
main = 0
"#,
        &["multiplicity %1", "aborting"],
    );
}

#[test]
fn mut_reborrows_to_ref_without_copy_dictionary_and_supports_chained_helpers() {
    expect_run(
        "mut-to-ref-reborrow-without-copy",
        r#"
data Endpoint
  | ProdDb
  | StagingDb

data %1 LinearConn
  | MkConn: Int -> Endpoint -> LinearConn

conn-port: Ref LinearConn -> Int
conn-port r = case r of
  MkConn p _ -> copyOut p

conn-host-bonus: Ref LinearConn -> Int
conn-host-bonus r = case r of
  MkConn _ ep -> case ep of
    ProdDb -> 12
    StagingDb -> 0

ping-and-score: Mut LinearConn -> Int
ping-and-score m =
  let p = conn-port m
      b = conn-host-bonus m
  in p + b

close-conn: LinearConn %1 -> Int
close-conn (MkConn p _) = p

main: [IO r] Int
main = do
  let c = MkConn 15 ProdDb
  score <- pure (ping-and-score c)
  let rest = close-conn c
  pure (score + rest)
"#,
        42,
    );
}

#[test]
fn escaping_cursor_view_enforces_nll_expiration_and_blocks_premature_consume_or_mut() {
    // Positive NLL: cursor `rows: Rows s` borrows `tx` mutably; after last use of
    // `rows`, the loan on `tx` expires so `exec-tx! tx` and `commit-tx! tx` succeed!
    expect_run(
        "nll-cursor-loan-expires-after-last-use",
        r#"
data %1 Tx
  | MkTx: Int -> Tx

data Rows (s: Region)
  | MkRows: Int -> Rows s

query-cursor: forall {s: Region}. Mut s Tx -> Int -> Rows s
query-cursor _ count = MkRows count

count-rows: forall {s: Region}. Rows s -> Int
count-rows (MkRows n) = n

touch-tx: Mut Tx -> Int
touch-tx _ = 10

commit-tx: Tx %1 -> Int
commit-tx (MkTx id) = id

main: [IO r] Int
main = do
  let tx = MkTx 20
  rows <- pure (query-cursor tx 12)
  let n = count-rows rows
  t <- pure (touch-tx tx)
  let c = commit-tx tx
  pure (n + t + c)
"#,
        42,
    );

    // Negative: consuming `tx` while `rows: Rows s` is still used afterward!
    expect_err(
        "consume-while-cursor-loan-still-live",
        r#"
data %1 Tx
  | MkTx: Int -> Tx

data Rows (s: Region)
  | MkRows: Int -> Rows s

query-cursor: forall {s: Region}. Mut s Tx -> Int -> Rows s
query-cursor _ count = MkRows count

count-rows: forall {s: Region}. Rows s -> Int
count-rows (MkRows n) = n

commit-tx: Tx %1 -> Int
commit-tx (MkTx id) = id

main: [IO r] Int
main = do
  let tx = MkTx 20
  rows <- pure (query-cursor tx 12)
  let c = commit-tx tx
  let n = count-rows rows
  pure (c + n)
"#,
        &["cannot consume", "active", "borrow", "live"],
    );

    // Negative: taking another `Mut` borrow on `tx` while `rows: Rows s` is still live!
    expect_err(
        "mut-borrow-while-cursor-loan-still-live",
        r#"
data %1 Tx
  | MkTx: Int -> Tx

data Rows (s: Region)
  | MkRows: Int -> Rows s

query-cursor: forall {s: Region}. Mut s Tx -> Int -> Rows s
query-cursor _ count = MkRows count

count-rows: forall {s: Region}. Rows s -> Int
count-rows (MkRows n) = n

touch-tx: Mut Tx -> Int
touch-tx _ = 10

commit-tx: Tx %1 -> Int
commit-tx (MkTx id) = id

main: [IO r] Int
main = do
  let tx = MkTx 20
  rows <- pure (query-cursor tx 12)
  t <- pure (touch-tx tx)
  let n = count-rows rows
  let c = commit-tx tx
  pure (n + t + c)
"#,
        &["conflicting borrow", "active", "Mut", "live"],
    );
}

#[test]
fn partial_application_retains_loan_and_prevents_use_after_consume() {
    // Positive: partially-applied `g = add-with-tx tx` used BEFORE `commit-tx tx`.
    expect_run(
        "partial-app-borrow-expires-before-consume",
        r#"
data %1 Tx
  | MkTx: Int -> Tx

add-with-tx: Mut Tx -> Int -> Int
add-with-tx _ x = x + 12

commit-tx: Tx %1 -> Int
commit-tx (MkTx n) = n

main: [IO r] Int
main = do
  let tx = MkTx 20
  g <- pure (add-with-tx tx)
  let r = g 10
  let c = commit-tx tx
  pure (r + c)
"#,
        42,
    );

    // Negative: consuming `tx` while partially-applied `g` is still called later!
    expect_err(
        "partial-app-consume-while-retained-closure-live",
        r#"
data %1 Tx
  | MkTx: Int -> Tx

add-with-tx: Mut Tx -> Int -> Int
add-with-tx _ x = x + 12

commit-tx: Tx %1 -> Int
commit-tx (MkTx n) = n

main: [IO r] Int
main = do
  let tx = MkTx 20
  g <- pure (add-with-tx tx)
  let c = commit-tx tx
  let r = g 10
  pure (r + c)
"#,
        &["cannot consume", "active", "borrow", "live"],
    );
}

#[test]
fn borrow_after_consume_and_partial_branch_affine_consume_are_rejected() {
    expect_err(
        "borrow-after-linear-consume",
        r#"
data %1 Tx
  | MkTx: Int -> Tx

tx-id: Ref Tx -> Int
tx-id r = case r of
  MkTx n -> copyOut n

commit-tx: Tx %1 -> Int
commit-tx (MkTx n) = n

main: Int
main =
  let tx = MkTx 10
      a = commit-tx tx
      b = tx-id tx
  in a + b
"#,
        &["use of consumed", "already consumed"],
    );

    // Positive: `%aff` resource consumed in one branch and untouched afterward.
    expect_run(
        "affine-partial-branch-unused-afterward",
        r#"
data %aff Lease
  | MkLease: Int -> Lease

release-lease: Lease %1 -> Int
release-lease (MkLease n) = n

run-flag: Bool -> Int
run-flag flag =
  let l = MkLease 42 in
  if flag then release-lease l else 0

main: Int
main = run-flag True
"#,
        42,
    );

    // Negative: `%aff` resource consumed in one branch and then borrowed after the join!
    expect_err(
        "affine-partial-branch-then-borrow",
        r#"
data %aff Lease
  | MkLease: Int -> Lease

release-lease: Lease %1 -> Int
release-lease (MkLease n) = n

peek-lease: Ref Lease -> Int
peek-lease r = case r of
  MkLease n -> copyOut n

bad: Bool -> Int
bad flag =
  let l = MkLease 42
      x = if flag then release-lease l else 0
  in x + peek-lease l

main: Int
main = bad True
"#,
        &["potentially consumed", "possibly-consumed", "consumed in a branch"],
    );
}

#[test]
fn same_call_aliasing_rejects_mut_overlap_and_allows_shared_ref_aliasing() {
    // Positive: two shared `Ref` borrows of the same `%1` resource in one call!
    expect_run(
        "same-call-shared-ref-aliasing",
        r#"
data %1 File
  | MkFile: Int -> File

diff-plus: Ref File -> Ref File -> Int
diff-plus a b =
  let va = (case a of MkFile x -> copyOut x)
      vb = (case b of MkFile y -> copyOut y)
  in va + vb

close-file: File %1 -> Int
close-file (MkFile x) = x

main: Int
main =
  let f = MkFile 14
      s = diff-plus f f
      c = close-file f
  in s + c
"#,
        42,
    );

    // Negative: `Mut` + `Mut` aliasing in one call.
    expect_err(
        "same-call-mut-mut-aliasing",
        r#"
data %1 File
  | MkFile: Int -> File

pipe-copy: Mut File -> Mut File -> Int
pipe-copy _ _ = 0

close-file: File %1 -> Int
close-file (MkFile x) = x

main: [IO r] Int
main = do
  let f = MkFile 1
  _ <- pure (pipe-copy f f)
  pure (close-file f)
"#,
        &["conflicting arguments", "exclusively", "Mut"],
    );

    // Negative: `Ref` + `Mut` aliasing in one call.
    expect_err(
        "same-call-ref-mut-aliasing",
        r#"
data %1 File
  | MkFile: Int -> File

mix-rw: Ref File -> Mut File -> Int
mix-rw _ _ = 0

close-file: File %1 -> Int
close-file (MkFile x) = x

main: [IO r] Int
main = do
  let f = MkFile 1
  _ <- pure (mix-rw f f)
  pure (close-file f)
"#,
        &["conflicting arguments", "exclusively", "Mut"],
    );

    // Negative: `Consume` + `Ref` aliasing in one call.
    expect_err(
        "same-call-consume-and-ref-aliasing",
        r#"
data %1 File
  | MkFile: Int -> File

consume-and-read: File %1 -> Ref File -> Int
consume-and-read (MkFile a) _ = a

main: Int
main =
  let f = MkFile 1 in
  consume-and-read f f
"#,
        &["conflicting arguments", "consumed", "multiplicity"],
    );
}

#[test]
fn repr_value_disjoint_subplace_borrows_and_in_place_mutation() {
    expect_run(
        "repr-value-disjoint-subplace-swap",
        r#"
import data/machine

#[repr(value)]
data Cell64 = {
  v: I64,
}

#[repr(value)]
data PairCells = {
  a: Cell64,
  b: Cell64,
}

swap-cells!: Mut Cell64 -> Mut Cell64 -> [IO r] Unit
swap-cells! x y = do
  let xv = x.v
      yv = y.v
  refSet x.v yv
  refSet y.v xv

read-cell: Ref Cell64 -> I64
read-cell c = c.v

main: [IO r] Int
main =
  withLocal (PairCells (Cell64 10) (Cell64 32)) (\p -> do
    swap-cells! p.a p.b
    let av = read-cell p.a
        bv = read-cell p.b
    pure (if eq-i64 av 32 && eq-i64 bv 10 then 42 else 1))
"#,
        42,
    );

    // Negative: overlapping sub-places `p.a` and `p.a` in `swap-cells!`.
    expect_err(
        "repr-value-overlapping-same-subplace",
        r#"
import data/machine

#[repr(value)]
data Cell64 = {
  v: I64,
}

#[repr(value)]
data PairCells = {
  a: Cell64,
  b: Cell64,
}

swap-cells!: Mut Cell64 -> Mut Cell64 -> [IO r] Unit
swap-cells! x y = do
  refSet x.v y.v

main: [IO r] Int
main =
  withLocal (PairCells (Cell64 1) (Cell64 2)) (\p -> do
    swap-cells! p.a p.a
    pure 0)
"#,
        &["conflicting arguments", "p.a"],
    );

    // Negative: overlapping parent `p` and child `p.a`.
    expect_err(
        "repr-value-overlapping-parent-and-child",
        r#"
import data/machine

#[repr(value)]
data Cell64 = {
  v: I64,
}

#[repr(value)]
data PairCells = {
  a: Cell64,
  b: Cell64,
}

touch-both!: Mut PairCells -> Ref Cell64 -> [IO r] Unit
touch-both! _ _ = pure ()

main: [IO r] Int
main =
  withLocal (PairCells (Cell64 1) (Cell64 2)) (\p -> do
    touch-both! p p.a
    pure 0)
"#,
        &["conflicting borrow", "conflicting arguments", "exclusively"],
    );
}

#[test]
fn shared_many_auto_mut_linear_refset_task_mut_and_region_escape_are_rejected() {
    // Reject auto-borrowing a `%many` local as `Mut Int`.
    expect_err(
        "shared-many-auto-borrow-mut",
        r#"
bump: Mut Int -> Int
bump m = copyOut m + 1

main: Int
main =
  let x = 10 in
  bump x
"#,
        &["cannot auto-borrow shared", "%many", "Mut"],
    );

    // Reject overwriting a `%1` resource through `refSet`.
    expect_err(
        "refset-overwrite-linear-resource",
        r#"
data %1 Tx
  | MkTx: Int -> Tx

bad: Mut Tx -> Unit
bad m = refSet m (MkTx 99)

main: Int
main = 0
"#,
        &["cannot overwrite linear or affine", "refSet"],
    );

    // Reject auto-borrowing a local into a caller signature region `r`.
    expect_err(
        "auto-borrow-caller-region-escape",
        r#"
data %aff Boxed
  | MkBoxed: Int -> Boxed

id-ref: forall {r: Region}. Ref r Boxed -> Ref r Boxed
id-ref x = x

bad: forall {r: Region}. Boxed %aff -> Ref r Boxed
bad b = id-ref b

main: Int
main = 0
"#,
        &["region escape", "outlive"],
    );

    // Reject capturing a linear resource by borrow in a multi-shot closure.
    expect_err(
        "linear-borrow-in-escaping-closure",
        r#"
data %1 Tx
  | MkTx: Int -> Tx

tx-id: Ref Tx -> Int
tx-id r = case r of
  MkTx n -> copyOut n

commit-tx: Tx %1 -> Int
commit-tx (MkTx n) = n

apply-twice: (Unit -> Int) -> Int
apply-twice f = f () + f ()

main: Int
main =
  let tx = MkTx 10
      s = apply-twice (\() -> tx-id tx)
      c = commit-tx tx
  in s + c
"#,
        &["escaping or multi-shot closure", "multiplicity", "capture"],
    );
}

#[test]
fn cross_module_borrows_preserve_abi_with_zero_heap_alloc_and_zero_rc_traffic() {
    let dir = make_project_dir("cross-mod-borrows");
    std::fs::write(
        dir.join("txlib.cinch"),
        r#"
import data/machine
export Tx, open-tx, tx-code, touch-tx, close-tx

data %1 Tx
  | MkTx: I64 -> Tx

open-tx: I64 -> Tx
open-tx n = MkTx n

tx-code: Ref Tx -> I64
tx-code r = case r of
  MkTx n -> copyOut n

touch-tx: Mut Tx -> I64 -> I64
touch-tx m delta = wrapping-add-i64 (tx-code m) delta

close-tx: Tx %1 -> I64
close-tx (MkTx n) = n
"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("Main.cinch"),
        r#"
import txlib
import data/machine

pipeline: I64 -> [IO r] I64
pipeline seed = do
  let tx = open-tx seed
  let a = tx-code tx
  b <- pure (touch-tx tx 12)
  let c = close-tx tx
  pure (wrapping-add-i64 (wrapping-add-i64 a b) c)

main: [IO r] Int
main = do
  tot <- pipeline 10
  pure (if eq-i64 tot 42 then 42 else 1)
"#,
    )
    .unwrap();

    let run_code = common::drive_with_profile(
        Mode::Run,
        StageMode::Refresh,
        &dir,
        "Main.cinch",
        None,
        &TargetProfile::native(),
    )
    .expect("cross-mod-borrows-run");
    assert_eq!(run_code, 42);

    let ir_path = dir.join("program.ll");
    let ir_code = common::drive_with_profile(
        Mode::EmitIr,
        StageMode::Refresh,
        &dir,
        "Main.cinch",
        Some(ir_path.clone()),
        &TargetProfile::native(),
    )
    .expect("cross-mod-borrows-ir");
    assert_eq!(ir_code, 0);
    let ir = std::fs::read_to_string(&ir_path).expect("read program.ll");
    common::cleanup(&dir);

    let mut user_ir = String::new();
    let mut in_user_fn = false;
    for line in ir.lines() {
        if line.starts_with("define ") {
            in_user_fn = (line.contains("txlib.") || line.contains("Main.pipeline") || line.contains("Main.main.lam0\"("))
                && !line.contains(".app\"(");
        }
        if in_user_fn {
            user_ir.push_str(line);
            user_ir.push('\n');
            if line == "}" {
                in_user_fn = false;
            }
        }
    }
    assert!(
        !user_ir.is_empty(),
        "expected IR definitions for txlib.* / Main.*:\n{ir}"
    );
    assert!(
        !user_ir.contains("@cinch_alloc"),
        "cross-module Ref/Mut borrows in pipeline must emit zero heap allocations:\n{user_ir}"
    );
    assert!(
        !user_ir.contains("@cinch_dup(")
            && !user_ir.contains("@cinch.rc.dup")
            && !user_ir.contains("@cinch.typed.rc.dup")
            && !user_ir.contains("@cinch_drop(")
            && !user_ir.contains("@cinch.rc.drop")
            && !user_ir.contains("@cinch.typed.rc.drop"),
        "cross-module Ref/Mut borrows on %1 Tx must emit zero dup/drop traffic:\n{user_ir}"
    );
}
