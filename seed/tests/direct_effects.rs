//! Slice 7: mockable `#[direct]` capability effects with linear handles and
//! `Throw` residual effects.

mod common;

use std::process::Command;

fn run_program(tag: &str, source: &str) -> i32 {
    let dir = common::project(tag, &[("Main.cinch", source)]);
    let exe = common::build(&dir, "Main.cinch", "prog").expect("build direct-effect program");
    let out = Command::new(&exe)
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_RC_DEBUG", "1")
        .output()
        .expect("run direct-effect program");
    out.status.code().expect("exit code")
}

#[test]
fn mock_sql_direct_effect_commits_and_propagates_throw() {
    let source = r#"
import effect/sql (Sql, Tx, MkTx, begin-tx!, exec-tx!, query-tx!, commit-tx!, rollback-tx!, with-tx!)
import effect/throw (Throw, throw)
import data/sql (SqlError, SqlErrDriver)

attempt: Bool -> Int
attempt fail = handle
    (handle
      (with-tx! (begin-tx!) (\tx -> do
          exec-tx! tx "insert"
          if fail then throw (SqlErrDriver "boom") else pure (7: Int)))
      with (handler Sql
        return x -> x
        begin-tx! resume k -> k (MkTx 1)
        exec-tx! _ msg resume k -> k ()
        query-tx! _ msg resume k -> k Nil
        commit-tx! tx resume k -> case tx of MkTx _ -> k ()
        rollback-tx! tx resume k -> case tx of MkTx _ -> k ()))
  with (handler Throw SqlError
    return x -> x
    throw e -> case e of
      SqlErrDriver _ -> 1
      _ -> 2)

main: Int
main = attempt True * 10 + attempt False
"#;
    assert_eq!(run_program("direct-sql", source), 17);
}

#[test]
fn mock_file_direct_effect_runs_and_rethrows() {
    let source = r#"
import effect/file (FileEffect, FileHandle, MkFileHandle, file-open!, file-read-bytes!, file-write-bytes!, file-sync-close!, with-file!)
import effect/fs (FsError, NotFound)
import effect/throw (Throw, throw)
import data/bytes
import data/path (path-from-string)

run: Bool -> Int
run fail = handle
    (handle
      (with-file! (file-open! (path-from-string "/tmp/mock"))
        (\h -> do
          file-write-bytes! h (bytes-new (0: Nat))
          if fail then throw NotFound else pure (7: Int)))
      with (handler FileEffect
        return x -> x
        file-open! _ resume k -> k (MkFileHandle (1: I64))
        file-read-bytes! _ resume k -> let b = bytes-new (0: Nat) in k b
        file-write-bytes! _ _ resume k -> k ()
        file-sync-close! h resume k -> case h of MkFileHandle _ -> k ()))
  with (handler Throw FsError
    return x -> x
    throw e -> 1)

main: Int
main = run True * 10 + run False
"#;
    assert_eq!(run_program("direct-file", source), 17);
}

#[test]
fn mock_fs_direct_effect_runs_and_rethrows() {
    let source = r#"
import effect/fs (FsEffect, FsFile, MkFsFile, FsError, NotFound, fs-open-file!, fs-read-file!, fs-write-file!, fs-close-file!, with-fs-file!)
import effect/throw (Throw, throw)
import data/path (path-from-string)
import data/bytes

run: Bool -> Int
run fail = handle
    (handle
      (with-fs-file! (fs-open-file! (path-from-string "/tmp/mock"))
        (\h -> do
          fs-write-file! h (bytes-new (0: Nat))
          if fail then throw NotFound else pure (7: Int)))
      with (handler FsEffect
        return x -> x
        fs-open-file! _ resume k -> k (MkFsFile (1: I64))
        fs-read-file! _ resume k -> let b = bytes-new (0: Nat) in k b
        fs-write-file! _ _ resume k -> k ()
        fs-close-file! h resume k -> case h of MkFsFile _ -> k ()))
  with (handler Throw FsError
    return x -> x
    throw e -> 1)

main: Int
main = run True * 10 + run False
"#;
    assert_eq!(run_program("direct-fs", source), 17);
}
