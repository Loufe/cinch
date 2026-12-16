mod common;

use std::process::Command;

fn run_program(tag: &str, files: &[(&str, &str)]) -> i32 {
    let dir = common::project(tag, files);
    let exe = common::build(&dir, "Main.cinch", "prog").expect("build class-method region program");
    Command::new(&exe)
        .env("CINCH_LEAK_CHECK", "1")
        .output()
        .expect("run class-method region program")
        .status
        .code()
        .unwrap_or(-1)
}

#[test]
fn recursive_generic_class_method_constructs_tuple_through_region_quantifier() {
    let lib = r#"
import effect/throw (Throw, throw)
export Reader, run-read

signature Reader a
  read: forall (r: Region). Mut r I64 -> [Mut r, Throw Int] a

instance Reader_I64: Reader I64
  read _m = pure (7: I64)

instance Reader_Pair: Reader a => Reader (a, Bool)
  read m = do
    x <- read m
    pure (x, True)

run-read: forall (r: Region). Mut r I64 -> [Mut r, Throw Int] (I64, Bool)
run-read m = read m
"#;
    let main = r#"
import ProbeLib
import effect/throw (Throw, throw)

run: Int
run = withLocal (0: I64) (\m ->
  handle (do
    p <- run-read m
    pure (case p of (n, b) -> if b && n == (7: I64) then 0 else 1)) with (handler Throw Int
    return x -> x
    throw e -> 1))

main: Int
main = run
"#;
    assert_eq!(
        run_program("class-method-regions", &[("ProbeLib.cinch", lib), ("Main.cinch", main)]),
        0
    );
}
