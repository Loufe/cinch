//! The mutable containers (`Data.Mutable.*`): the behaviour program
//! `fixtures/mutable_containers.cinch`, compiled and run through the
//! driver the CLI uses, plus the source-level properties the trusted core
//! rests on.
//!
//! The program's exit code is its verdict: 0 when every check passed,
//! otherwise the number of the first check that failed, in `CHECKS`
//! order. The checks cover growth and indexing (`Vec`, `Deque`), the
//! middle operations and the introsort (random, sorted, reversed and
//! constant inputs, and a `String` comparator), freezing and thawing
//! against `Data.Array`, iteration whose action mutates the container,
//! the hash table at 50,000 keys, delete churn (twenty rounds of 5,000
//! inserts and deletes must leave the capacity where it was: the F14
//! overflow counts make deletion tombstone-free), 300 keys sharing one
//! digest, `String` keys through the whole update family, the set, the
//! ring wrapping while it grows, the 4-ary heap (min, max and Floyd
//! build), the fixed array and the cell, the B-tree against a model over
//! 40,000 random inserts and deletes (with `btree-verify` checking its
//! whole structure every 2,000 steps, then floor, ceiling, range folds and
//! a draining pop-min), the ordered set, the bitset, union-find, the
//! insertion-ordered map against a model of its order under random swap-
//! and shift-removes, and the LRU cache against a list model of recency
//! and eviction.
//!
//! A container bug that reads an empty slot is not a wrong answer here but
//! a trap (`cinch_slots_fault`, exit 71), so the leak line and the exit
//! code together say the program both computed the right answers and kept
//! every reference count balanced.

mod common;

const MAIN: &str = include_str!("fixtures/mutable_containers.cinch");

/// The modules a client copies beside its entry file (the non-embedded
/// source closure: `Data.Mutable.*` and `Data.Array`).
const MODULES: &[(&str, &str)] = &[
    ("data/mutable/internal/vec.cinch", include_str!("../../packages/stdlib/data/mutable/internal/vec.cinch")),
    ("data/mutable/vec.cinch", include_str!("../../packages/stdlib/data/mutable/vec.cinch")),
    ("data/mutable/bytes.cinch", include_str!("../../packages/stdlib/data/mutable/bytes.cinch")),
    ("data/mutable/hash-table.cinch", include_str!("../../packages/stdlib/data/mutable/hash-table.cinch")),
    ("data/mutable/hash-set.cinch", include_str!("../../packages/stdlib/data/mutable/hash-set.cinch")),
    ("data/mutable/deque.cinch", include_str!("../../packages/stdlib/data/mutable/deque.cinch")),
    ("data/mutable/heap.cinch", include_str!("../../packages/stdlib/data/mutable/heap.cinch")),
    ("data/mutable/array.cinch", include_str!("../../packages/stdlib/data/mutable/array.cinch")),
    ("data/mutable/var.cinch", include_str!("../../packages/stdlib/data/mutable/var.cinch")),
    ("data/mutable/btree.cinch", include_str!("../../packages/stdlib/data/mutable/btree.cinch")),
    ("data/mutable/btree-set.cinch", include_str!("../../packages/stdlib/data/mutable/btree-set.cinch")),
    ("data/mutable/bit-set.cinch", include_str!("../../packages/stdlib/data/mutable/bit-set.cinch")),
    ("data/mutable/union-find.cinch", include_str!("../../packages/stdlib/data/mutable/union-find.cinch")),
    ("data/mutable/index-map.cinch", include_str!("../../packages/stdlib/data/mutable/index-map.cinch")),
    ("data/mutable/lru-cache.cinch", include_str!("../../packages/stdlib/data/mutable/lru-cache.cinch")),
    ("data/mutable.cinch", include_str!("../../packages/stdlib/data/mutable.cinch")),
    ("data/array.cinch", include_str!("../../packages/stdlib/data/array.cinch")),
];

/// The checks, in the order `main` runs them (exit code k names check k).
const CHECKS: &[&str] = &[
    "vec-basics",
    "vec-middle",
    "vec-sort",
    "vec-views",
    "table-scale",
    "table-delete-churn",
    "table-collisions",
    "table-updates",
    "set",
    "deque",
    "heap",
    "array-var",
    "btree-against-a-model",
    "btree-set",
    "bitset",
    "union-find",
    "index-map-against-a-model",
    "lru-cache-against-a-model",
];

fn project(tag: &str, main: &str) -> std::path::PathBuf {
    let mut files: Vec<(&str, &str)> = MODULES.to_vec();
    files.push(("Main.cinch", main));
    common::project(tag, &files)
}

#[test]
fn every_container_check_passes() {
    let dir = project("mutable_behaviour", MAIN);
    let code = common::run(&dir, "Main.cinch");
    common::cleanup(&dir);
    assert_eq!(
        code,
        0,
        "the mutable containers' first failed check is {}",
        usize::try_from(code)
            .ok()
            .and_then(|k| k.checked_sub(1))
            .and_then(|k| CHECKS.get(k))
            .copied()
            .unwrap_or("not a check number (a trap or a crash)")
    );
}

#[test]
fn a_later_use_fixes_one_monomorphic_hash_key() {
    let source = r#"import data/mutable/hash-table
main: [Mut r] Int
main = do
  t <- hash-table-new
  before <- hash-table-member t 3
  hash-table-insert t (3: Nat) True
  if before then 1 else if hash-table-member t (3: Nat) then 0 else 2
"#;
    let dir = project("mutable_inferred_hash_key", source);
    assert_eq!(common::run(&dir, "Main.cinch"), 0);
    common::cleanup(&dir);

    let mixed = source.replace("else if hash-table-member t (3: Nat)", "else if hash-table-member t True");
    let dir = project("mutable_conflicting_hash_keys", &mixed);
    let error = common::check(&dir, "Main.cinch").expect_err("all uses share one hash-key type");
    common::cleanup(&dir);
    assert!(error.contains("Nat") && error.contains("Bool"), "{error}");
}

#[test]
fn the_facade_reexports_every_container() {
    // One import, `Data.Mutable`, reaches every container's vocabulary.
    let main = r#"

import data/option
import data/mutable

main: [Mut r] Int
main = do
  v <- vec-from-list (Cons (3: Nat) (Cons 1 (Cons 2 Nil)))
  vec-sort v
  t <- hash-table-new
  hash-table-insert t "k" (1: Nat)
  q <- deque-new
  deque-push-front q (5: Nat)
  h <- heap-from-list (Cons (4: Nat) (Cons 2 Nil))
  c <- var-new (0: Nat)
  var-write c 9
  a <- mut-array-new 2 (7: Nat)
  hs <- hash-set-from-list (Cons (1: Nat) (Cons 1 Nil))
  bt <- btree-from-list (Cons ((2: Nat), "b") (Cons (1, "a") Nil))
  im <- index-map-from-list (Cons ("z", (1: Nat)) Nil)
  lru <- lru-new 4
  _ <- lru-put lru (1: Nat) (2: Nat)
  bits <- bitset-from-list (Cons 3 Nil)
  uf <- union-find-new 3
  bs <- btree-set-from-list (Cons (5: Nat) Nil)
  if btree-size bt == 2 && index-map-size im == 1 && lru-size lru == 1 && bitset-count bits == 1
     && union-find-set-count uf == 3 && btree-set-size bs == 1 && vec-length v == 3 && hash-table-size t == 1 && deque-length q == 1 && heap-length h == 2
     && var-read c == 9 && mut-array-length a == 2 && hash-set-size hs == 1 then 0 else 1
"#;
    let dir = project("mutable_facade", main);
    let code = common::run(&dir, "Main.cinch");
    common::cleanup(&dir);
    assert_eq!(code, 0);
}

#[test]
fn a_pure_function_cannot_touch_a_container() {
    // The `Mut r` row is the capability: a definition without it in its
    // row cannot call a container operation, so purity is kept by the
    // checker, not by convention.
    let main = r#"

import data/mutable/vec

sneaky: U64 -> U64
sneaky n = do
  v <- vec-new
  vec-push v n
  vec-length v

main: [Mut r] Int
main = if sneaky 3 == 1 then 0 else 1
"#;
    let dir = project("mutable_purity", main);
    let checked = common::check(&dir, "Main.cinch");
    common::cleanup(&dir);
    let err = checked.expect_err("a pure definition calling a container operation must be refused");
    assert!(err.contains("effect rows do not match"), "{err}");
}

#[test]
fn the_trusted_core_never_leaves_its_modules() {
    // Every module declares the `cinch.runtime.slots*` intrinsics it uses
    // privately; none may appear in an export list, since a read of an
    // unwritten slot is only sound behind a container's own invariant.
    for (name, source) in MODULES.iter().filter(|(n, _)| n.starts_with("Data.Mutable.")) {
        let imported: Vec<&str> = source
            .lines()
            .filter_map(|l| l.trim().strip_prefix("foreign import ccall \"cinch.runtime.slots"))
            .filter_map(|rest| rest.split('"').nth(1))
            .filter_map(|rest| rest.split_whitespace().next())
            .collect();
        for line in source.lines().map(str::trim).filter(|l| l.starts_with("export ")) {
            for word in line.trim_start_matches("export ").split(',').map(str::trim) {
                assert!(!imported.contains(&word), "{name} exports its trusted intrinsic {word}");
            }
        }
    }
}

fn assert_mutable_exhausts_heap(tag: &str, main: &str) {
    let dir = project(tag, main);
    let exe = common::build_executable(&dir, "Main.cinch", "mut-oversized")
        .unwrap_or_else(|e| panic!("{tag}: {e}"));
    let out = std::process::Command::new(&exe)
        .env("CINCH_HEAP_LIMIT", "256M")
        .output()
        .expect("run oversized mutable capacity probe");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(
        out.status.code(),
        Some(73),
        "{tag}: expected exit 73 (exhausted: heap), got {:?}; stderr:\n{stderr}",
        out.status.code()
    );
    assert!(
        stderr.contains("exhausted: heap"),
        "{tag}: expected 'exhausted: heap' in stderr:\n{stderr}"
    );
    assert!(
        !stderr.contains("corrupt"),
        "{tag}: unexpected corrupt panic in stderr:\n{stderr}"
    );
    common::cleanup(&dir);
}

#[test]
fn oversized_mutable_capacities_exhaust_heap_cleanly() {
    let noop = r#"import data/mutable/vec
main: [Mut r] Int
main = do
  v <- vec-new
  vec-reserve v 0
  vec-push v (1: Int)
  vec-reserve v 0
  if vec-length v == 1 then 0 else 1
"#;
    let dir = project("mut-vec-reserve-zero", noop);
    assert_eq!(common::run(&dir, "Main.cinch"), 0);
    common::cleanup(&dir);

    assert_mutable_exhausts_heap(
        "mut-vec-reserve-empty-2p63",
        r#"import data/mutable/vec
main: [Mut r] Int
main = do
  v <- vec-new
  vec-reserve v 9223372036854775808
  vec-push v (0: Int)
  0
"#,
    );

    assert_mutable_exhausts_heap(
        "mut-vec-reserve-nonempty-overflow",
        r#"import data/mutable/vec
main: [Mut r] Int
main = do
  v <- vec-from-list (Cons (1: Int) (Cons 2 Nil))
  vec-reserve v 18446744073709551614
  0
"#,
    );

    assert_mutable_exhausts_heap(
        "mut-deque-with-capacity-2p63",
        r#"import data/mutable/deque
main: [Mut r] Int
main = do
  q <- deque-with-capacity 9223372036854775808
  deque-push-back q (0: Int)
  0
"#,
    );

    assert_mutable_exhausts_heap(
        "mut-heap-with-capacity-2p63",
        r#"import data/mutable/heap
main: [Mut r] Int
main = do
  h <- heap-with-capacity 9223372036854775808
  heap-push h (0: Int)
  0
"#,
    );

    assert_mutable_exhausts_heap(
        "mut-array-new-2p63",
        r#"import data/mutable/array
main: [Mut r] Int
main = do
  _ <- mut-array-new 9223372036854775808 (0: Int)
  0
"#,
    );

    assert_mutable_exhausts_heap(
        "mut-union-find-new-2p63",
        r#"import data/mutable/union-find
main: [Mut r] Int
main = do
  _ <- union-find-new 9223372036854775808
  0
"#,
    );
}
