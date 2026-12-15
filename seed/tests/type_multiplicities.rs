//! Slice 1: Type-level multiplicities (`data %1`, `data %aff`, `opaque data`,
//! `opaque type`), structural `type_mult` containment, signature honesty,
//! `Copy`/`Share` exclusion, and Perceus uniqueness RC / `Reuse` / `mark_mt`
//! bypass.
//!
//! Routed entirely through `common::source_frontend` for 100% parity testing
//! on both the Rust seed and the Stage 3 self-hosted compiler.

mod common;

use cinch::check::StageMode;
use cinch::core::TargetProfile;
use cinch::driver::Mode;
use common::source_frontend::{
    check_sources, emit_project_source_ir_profile, run_source,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

fn make_project_dir(tag: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("cinch_mult_{tag}_{}_{n}", std::process::id()));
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
fn data_erased_zero_multiplicity_and_prop_runtime_mult_are_rejected() {
    expect_err(
        "data-mult-zero",
        r#"
data %0 Ghost
  | MkGhost: Int -> Ghost

main: Int
main = 0
"#,
        &["%0", "erased", "prop"],
    );

    expect_err(
        "prop-data-runtime-mult",
        r#"
data %1 Witness: Prop
  | MkWitness: Witness

main: Int
main = 0
"#,
        &["Prop", "erased", "multiplicity"],
    );
}

#[test]
fn linear_data_enforces_exact_once_consumption_and_rejects_drop_or_dup() {
    // Positive: consumed once on every path.
    expect_run(
        "linear-consumed-once",
        r#"
data %1 Tx
  | MkTx: Int -> Tx

open-tx: Int -> Tx
open-tx n = MkTx n

commit-tx: Tx %1 -> Int
commit-tx (MkTx n) = n + 10

main: Int
main =
  let tx = open-tx 32 in
  commit-tx tx
"#,
        42,
    );

    // Negative: dropped unused local.
    expect_err(
        "linear-dropped",
        r#"
data %1 Tx
  | MkTx: Int -> Tx

main: Int
main =
  let tx = MkTx 1 in
  0
"#,
        &["multiplicity %1", "exactly once"],
    );

    // Negative: dropped via wildcard in `do`.
    expect_err(
        "linear-wildcard-drop",
        r#"
effect Db
  begin-tx: Unit -> [Db] Tx

data %1 Tx
  | MkTx: Int -> Tx

bad: Unit -> [Db] Int
bad _ = do
  _ <- begin-tx ()
  0

main: Int
main = 0
"#,
        &["multiplicity %1", "exactly once"],
    );

    // Negative: asymmetric `if` branch consumption.
    expect_err(
        "linear-asymmetric-branch",
        r#"
data %1 Tx
  | MkTx: Int -> Tx

close-tx: Tx %1 -> Int
close-tx (MkTx _) = 1

bad: Bool -> Int
bad flag =
  let tx = MkTx 9 in
  if flag then close-tx tx else 0

main: Int
main = bad True
"#,
        &["multiplicity %1", "exactly once"],
    );

    // Negative: duplicated linear local.
    expect_err(
        "linear-duplicated",
        r#"
data %1 Tx
  | MkTx: Int -> Tx

close-tx: Tx %1 -> Int
close-tx (MkTx n) = n

bad: Int
bad =
  let tx = MkTx 5 in
  close-tx tx + close-tx tx

main: Int
main = 0
"#,
        &["multiplicity %1", "exactly once"],
    );
}

#[test]
fn affine_data_allows_drop_but_rejects_duplication() {
    expect_run(
        "affine-drop-and-move",
        r#"
data %aff Ticket
  | MkTicket: Int -> Int -> Ticket

redeem: Ticket -> Int
redeem (MkTicket a b) = a + b

main: Int
main =
  let unused = MkTicket 100 200
      used = MkTicket 19 23
  in redeem used
"#,
        42,
    );

    expect_err(
        "affine-duplicated",
        r#"
data %aff Ticket
  | MkTicket: Int -> Int -> Ticket

redeem: Ticket -> Int
redeem (MkTicket a b) = a + b

bad: Int
bad =
  let t = MkTicket 1 2 in
  redeem t + redeem t

main: Int
main = 0
"#,
        &["multiplicity %aff", "at most once"],
    );
}

#[test]
fn structural_containment_through_option_result_tuples_and_records() {
    // Positive: `Option Tx` inherits `%1`; matching `Some tx` transfers obligation to `tx`
    // while `None` introduces zero linear obligations.
    expect_run(
        "option-and-tuple-containment",
        r#"
import data/option

data %1 Tx
  | MkTx: Int -> Tx

close-tx: Tx %1 -> Int
close-tx (MkTx v) = v

consume-opt: Option Tx %1 -> Int
consume-opt opt = case opt of
  Some tx -> close-tx tx
  None -> 7

main: Int
main =
  let pair = (Some (MkTx 35), 0) in
  case pair of
    (opt, _) -> consume-opt opt + consume-opt None
"#,
        42,
    );

    // Negative: dropping `Some (MkTx 1)` (`Option Tx` is `%1`) is rejected!
    expect_err(
        "drop-option-linear",
        r#"
import data/option

data %1 Tx
  | MkTx: Int -> Tx

main: Int
main =
  let opt = Some (MkTx 1) in
  0
"#,
        &["multiplicity %1", "exactly once"],
    );

    // Negative: wildcard-dropping the `%1` payload inside `Some _ -> 0` is rejected!
    expect_err(
        "wildcard-drop-inside-some",
        r#"
import data/option

data %1 Tx
  | MkTx: Int -> Tx

bad: Option Tx %1 -> Int
bad opt = case opt of
  Some _ -> 0
  None -> 0

main: Int
main = 0
"#,
        &["multiplicity %1", "exactly once"],
    );

    // Positive: disjoint field projection on a `%1` record consumes it once.
    expect_run(
        "disjoint-linear-record-projection",
        r#"
data %1 Token
  | MkToken: Int -> Token

open-tok: Token %1 -> Int
open-tok (MkToken n) = n

data PairRec = {
  tok: Token,
  extra: Int
}

consume-rec: PairRec %1 -> Int
consume-rec r = open-tok r.tok + r.extra

main: Int
main =
  let r = PairRec { tok = MkToken 40, extra = 2 } in
  consume-rec r
"#,
        42,
    );
    // Negative: projecting only the `%many` field of a `%1` record drops its `%1` field!
    expect_err(
        "partial-record-projection-dropping-linear-field",
        r#"
data %1 Token
  | MkToken: Int -> Token

data PairRec = {
  tok: Token,
  extra: Int
}

bad-rec: PairRec %1 -> Int
bad-rec r = r.extra

main: Int
main = 0
"#,
        &["multiplicity %1", "exactly once"],
    );
}

#[test]
fn signature_honesty_requires_explicit_linear_arrow_annotation() {
    // Unannotated `Tx -> Int` signature must be rejected.
    expect_err(
        "unannotated-linear-param-sig",
        r#"
data %1 Tx
  | MkTx: Int -> Tx

bad: Tx -> Int
bad (MkTx _) = 0

main: Int
main = 0
"#,
        &["%1", "annotated", "linear"],
    );

    // Passing `%1` value to unrestricted polymorphic `forall a. a -> Int` must be rejected.
    expect_err(
        "pass-linear-to-poly-many",
        r#"
data %1 Tx
  | MkTx: Int -> Tx

sink: forall a. a -> Int
sink _ = 0

main: Int
main =
  let tx = MkTx 1 in
  sink tx
"#,
        &["%1", "linear"],
    );
}

#[test]
fn opaque_data_hides_constructors_and_exports_mult_in_interface() {
    let dir = make_project_dir("opaque-data-mult");
    std::fs::write(
        dir.join("lib.cinch"),
        r#"
export Conn, Plain, conn-open, conn-close

opaque data %1 Conn
  | MkConn: Int -> Int -> Conn

data Plain
  | MkPlain: Int -> Plain

conn-open: Int -> Conn
conn-open x = MkConn x 10

conn-close: Conn %1 -> Int
conn-close (MkConn x y) = x + y
"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("Main.cinch"),
        r#"
import lib

main: Int
main =
  let c = conn-open 32 in
  conn-close c
"#,
    )
    .unwrap();

    let ifaces = common::check_interfaces(&dir, "Main.cinch")
        .expect("opaque data interface check");
    let lib = ifaces.iter().find(|i| i.module == "lib").expect("lib interface");
    let conn = lib.exports.types.iter().find(|t| t.name == "Conn").expect("Conn type export");
    assert_eq!(conn.mult.as_deref(), Some("%1"), "Conn must publish mult=%1 in .cinchif");
    assert!(
        conn.ctors.iter().all(|c| c.private),
        "opaque data constructors must be marked private in .cinchif: {:?}",
        conn.ctors
    );
    let plain = lib.exports.types.iter().find(|t| t.name == "Plain").expect("Plain type export");
    assert_eq!(plain.mult, None, "%many types must omit mult in .cinchif");
    assert!(!lib.to_json().contains("\"mult\":\"%many\""));
    let code = common::drive_with_profile(
        Mode::Run,
        StageMode::Refresh,
        &dir,
        "Main.cinch",
        None,
        &TargetProfile::native(),
    )
    .expect("opaque-data-run");
    assert_eq!(code, 42);
    common::cleanup(&dir);

    // Constructing `MkConn` outside `lib` must fail!
    let bad_dir = make_project_dir("opaque-data-private-ctor");
    std::fs::write(
        bad_dir.join("lib.cinch"),
        r#"
export Conn, conn-close

opaque data %1 Conn
  | MkConn: Int -> Conn

conn-close: Conn %1 -> Int
conn-close (MkConn x) = x
"#,
    )
    .unwrap();
    std::fs::write(
        bad_dir.join("Main.cinch"),
        r#"
import lib

main: Int
main = conn-close (MkConn 1)
"#,
    )
    .unwrap();
    let res = common::drive_with_profile(
        Mode::Check,
        StageMode::Refresh,
        &bad_dir,
        "Main.cinch",
        None,
        &TargetProfile::native(),
    );
    match res {
        Ok(0) => panic!("constructing private opaque data constructor outside defining module must fail"),
        Ok(_) => {}
        Err(msg) => assert!(
            ["unknown", "not exported", "not in scope", "unmodeled", "exited"]
                .iter()
                .any(|n| msg.contains(n)),
            "unexpected error: {msg}"
        ),
    }
    common::cleanup(&bad_dir);
}

#[test]
fn copy_and_share_exclude_linear_and_affine_types_while_allowing_move_transfer() {
    // Shared capture across two `spawn` tasks is rejected (`!Share`),
    // while single-owner move transfer into one `spawn` task succeeds!
    expect_err(
        "affine-not-share-across-two-tasks",
        r#"
data %aff Lease
  | MkLease: Int -> Int -> Lease

read-lease: Lease -> Int
read-lease (MkLease a b) = a + b

#[diverges]
bad: forall r. Lease -> [Async r, IO r, Cancel r] Result LoadError (Int, Int)
bad l = withScope $ \s -> do
  h1 <- spawn s (\() -> Ok (read-lease l))
  h2 <- spawn s (\() -> Ok (read-lease l))
  joinAllOrCancel s h1 h2

main: Int
main = 0
"#,
        &["at most once", "shareable", "Share", "used 2 time(s)"],
    );

    // Single-owner move transfer of `DeepUnique` `%1` resource into `spawn` and over `Channel` succeeds!
    let transfer_src = r#"
import data/machine
import effect/channel

data %1 Packet
  | MkPacket: I64 -> I64 -> Packet

unpack-pkt: Packet %1 -> I64
unpack-pkt (MkPacket a b) = wrapping-add-i64 a b

#[diverges]
relay: forall r. Channel Packet -> Packet %1 -> Packet %1 -> [Async r, IO r, Cancel r, Channel] Result LoadError (I64, I64, I64)
relay ch pkt pkt2 = withScope $ \s -> do
  producer <- spawn s (\() -> case channel-send ch pkt of
    Ok () -> Ok (0: I64)
    Err (SendClosed p) -> Ok (unpack-pkt p)
    Err (SendFull p) -> Ok (unpack-pkt p)
    Err (SendCancelled p) -> Ok (unpack-pkt p))
  consumer <- spawn s (\() -> case channel-recv ch of
    Ok p -> Ok (unpack-pkt p)
    Err _ -> Ok (0: I64))
  direct <- spawn s (\() -> Ok (unpack-pkt pkt2))
  joinAllOrCancel s producer consumer direct

#[diverges]
main: [Async r, IO r, Cancel r, Channel] Int
main = do
  ch <- (channel-new (2: U64): [Channel] Channel Packet)
  res <- relay ch (MkPacket 19 13) (MkPacket 4 6)
  pure (case res of
    Ok (_, from_chan, from_direct) ->
      if eq-i64 (wrapping-add-i64 from_chan from_direct) 42 then 42 else 2
    Err _ -> 1)
"#;
    expect_run("deep-unique-channel-and-spawn-transfer", transfer_src, 42);
    let ir = emit_project_source_ir_profile(transfer_src, &TargetProfile::native())
        .expect("emit_ir for DeepUnique transfer");
    assert!(
        ir.contains("call i64 @cinch_task_spawn_unique("),
        "DeepUnique spawn closure (`direct`) must emit a call to @cinch_task_spawn_unique:\n{ir}"
    );
    assert!(
        ir.contains("call i64 @cinch_channel_new(i64") && ir.contains(", i64 3)"),
        "Channel of DeepUnique Packet must initialize with SCAN_UNIQUE (3):\n{ir}"
    );
}

#[test]
fn perceus_uniqueness_elides_rc_branches_and_unboxes_single_word_handles() {
    let dir = make_project_dir("perceus-bypass");
    std::fs::write(
        dir.join("handles.cinch"),
        r#"
import data/machine
export Fd, fd-open, fd-num, Frame, frame-new, frame-bump, frame-sum

data %1 Fd
  | MkFd: I64 -> Fd

fd-open: I64 -> Fd
fd-open n = MkFd n

fd-num: Fd %1 -> I64
fd-num (MkFd n) = n

data %1 Frame
  | MkFrame: I64 -> I64 -> Frame

frame-new: I64 -> I64 -> Frame
frame-new a b = MkFrame a b

frame-bump: Frame %1 -> Frame
frame-bump (MkFrame a b) = MkFrame (wrapping-add-i64 a 1) (wrapping-add-i64 b 2)

frame-sum: Frame %1 -> I64
frame-sum (MkFrame a b) = wrapping-add-i64 a b
"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("Main.cinch"),
        r#"
import handles
import data/machine

main: Int
main =
  let fd = fd-open 10
      f0 = frame-new 14 15
      f1 = frame-bump f0
      tot = wrapping-add-i64 (fd-num fd) (frame-sum f1)
  in if eq-i64 tot 42 then 42 else 1
"#,
    )
    .unwrap();

    let ifaces = common::check_interfaces(&dir, "Main.cinch").expect("interfaces");
    let handles = ifaces.iter().find(|i| i.module == "handles").expect("handles interface");
    let fd_layout = handles.layouts.iter().find(|l| l.name == "Fd").expect("Fd layout");
    assert_eq!(fd_layout.repr, "unboxed", "single-word %1 Fd must auto-unbox");

    let run_code = common::drive_with_profile(
        Mode::Run,
        StageMode::Refresh,
        &dir,
        "Main.cinch",
        None,
        &TargetProfile::native(),
    )
    .expect("perceus-bypass-run");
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
    .expect("emit_ir for Perceus bypass");
    assert_eq!(ir_code, 0);
    let ir = std::fs::read_to_string(&ir_path).expect("read program.ll");
    common::cleanup(&dir);

    // Extract the direct LLVM IR function bodies belonging to `handles.*` and `Main.*`
    // (excluding pre-emitted base library modules and generic `.app` partial-application stubs).
    let mut user_ir = String::new();
    let mut in_user_fn = false;
    for line in ir.lines() {
        if line.starts_with("define ") {
            in_user_fn = (line.contains("handles.") || line.contains("Main.") || line.contains(".main\"("))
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
        "expected user IR definitions for handles.* and Main.*:\n{ir}"
    );
    assert!(
        !user_ir.contains("@cinch.rc.unique(") && !user_ir.contains("@cinch.typed.rc.unique("),
        "linear %1 Frame reuse/release must emit zero rc.unique branches:\n{user_ir}"
    );
    assert!(
        !user_ir.contains("@cinch_dup(")
            && !user_ir.contains("@cinch.rc.dup")
            && !user_ir.contains("@cinch.typed.rc.dup"),
        "linear %1 types must emit zero dup operations:\n{user_ir}"
    );
}
