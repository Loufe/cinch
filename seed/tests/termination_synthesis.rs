//! Measures the checker finds for itself: a guarded loop states its own
//! bound, so no `#[decreases]` and no `#[diverges]` is needed. Each accepted
//! shape is paired with the same shape broken, which must still be refused.
//!
//! The programs run against the real base library through the selected
//! frontend, so the same file pins the Rust seed and a staged compiler.

mod common;

use common::source_frontend::check_sources;

/// Both compilers name the property the same way; the rest of the sentence
/// differs between the Rust seed and the self-hosted checker.
const REFUSED: &str = "terminat";

fn accepts(name: &str, src: &str) {
    if let Err(error) = check_sources(src, name) {
        panic!("{name}: expected the module to check: {error}");
    }
}

fn rejects(name: &str, src: &str, needle: &str) {
    match check_sources(src, name) {
        Ok(()) => panic!("{name}: expected an error containing {needle:?}"),
        Err(error) => assert!(
            error.contains(needle),
            "{name}: error {error:?} does not contain {needle:?}"
        ),
    }
}

#[test]
fn a_loop_under_a_with_binding_is_total() {
    // The loop sits under `with (add = ...) in`; the guard walk descends through it.
    accepts(
        "with-loop",
        "import data/machine (WrappingAddI64)\n\
         \n\
         zero-poly: I64 -> I64 -> I64\n\
         zero-poly off acc = with (add = WrappingAddI64) in\n\
         \x20 if off < 512 then zero-poly (off + 16) (acc + 1)\n\
         \x20 else acc\n\
         \n\
         main: Int\n\
         main = 0\n",
    );
}

#[test]
fn a_stuck_loop_under_a_with_binding_is_refused() {
    // The same shape with a cursor that never moves.
    rejects(
        "with-stuck",
        "import data/machine (WrappingAddI64)\n\
         \n\
         stuck: I64 -> I64 -> I64\n\
         stuck off acc = with (add = WrappingAddI64) in\n\
         \x20 if off < 512 then stuck off (acc + 1)\n\
         \x20 else acc\n\
         \n\
         main: Int\n\
         main = 0\n",
        REFUSED,
    );
}

#[test]
fn a_loop_in_a_do_block_is_total() {
    // The guard and the recursive call are the last statement of a `do` block.
    accepts(
        "do-loop",
        "import effect/concurrent/atomic as atomic
import effect/concurrent/atomic\n\
         walk: Atomic U64 -> U32 -> U32 -> [MVar] U64\n\
         walk cell n i = do\n\
         \x20 v <- atomic/load cell Acquire\n\
         \x20 if ge-u32 i n then v else walk cell n (wrapping-add-u32 i 1)\n\
         \n\
         main: Int\n\
         main = 0\n",
    );
}

#[test]
fn a_stuck_loop_in_a_do_block_is_refused() {
    // A `do` loop whose counter stands still.
    rejects(
        "do-stuck",
        "import effect/concurrent/atomic as atomic
import effect/concurrent/atomic\n\
         spin: Atomic U64 -> U32 -> U32 -> [MVar] U64\n\
         spin cell n i = do\n\
         \x20 v <- atomic/load cell Acquire\n\
         \x20 if ge-u32 i n then v else spin cell n i\n\
         \n\
         main: Int\n\
         main = 0\n",
        REFUSED,
    );
}

#[test]
fn a_block_step_guard_is_total() {
    // `i + 16 <= len` bounds an expression, not a bare variable: the measure is `len - i`.
    accepts(
        "block-guard",
        "import data/bytes as bytes\n\
         blocks: Bytes -> Nat -> Nat -> Nat\n\
         blocks b i acc = if i + 16 <= bytes/len b then blocks b (i + 16) (acc + 1) else acc\n\
         \n\
         main: Int\n\
         main = 0\n",
    );
}

#[test]
fn a_block_step_guard_with_a_stuck_cursor_is_refused() {
    // The compound guard alone proves nothing when the cursor does not advance.
    rejects(
        "block-stuck",
        "import data/bytes as bytes\n\
         blocks: Bytes -> Nat -> Nat -> Nat\n\
         blocks b i acc = if i + 16 <= bytes/len b then blocks b i (acc + 1) else acc\n\
         \n\
         main: Int\n\
         main = 0\n",
        REFUSED,
    );
}

#[test]
fn a_sum_guard_is_total() {
    // `i + acc >= total` with only `acc` moving: `total - (i + acc)` decreases.
    accepts(
        "sum-guard",
        "same: Nat -> Nat -> Nat -> Nat\n\
         same i total acc =\n\
         \x20 if i + acc >= total then acc\n\
         \x20 else same i total (acc + 1)\n\
         \n\
         main: Int\n\
         main = 0\n",
    );
}

#[test]
fn a_mutual_cursor_pair_is_total() {
    // Two scanners hand an advancing cursor to each other; one shared measure `len - i` proves the cycle.
    accepts(
        "mutual-pair",
        "import data/bytes as bytes\n\
         skip-a: Bytes -> Nat -> Nat\n\
         skip-a b i = if i >= bytes/len b then i else if bytes/get b i == 97 then skip-b b (i + 1) else i\n\
         \n\
         skip-b: Bytes -> Nat -> Nat\n\
         skip-b b i = if i >= bytes/len b then i else if bytes/get b i == 98 then skip-a b (i + 1) else i\n\
         \n\
         main: Int\n\
         main = 0\n",
    );
}

#[test]
fn a_mutual_dispatcher_needs_a_ranking() {
    // `value` calls `items` at the same cursor and `items` calls back one further on: the cycle needs a lexicographic rank after the shared measure.
    accepts(
        "mutual-rank",
        "import data/bytes as bytes\n\
         at: Bytes -> Nat -> Nat\n\
         at b i = if i < bytes/len b then bytes/get b i else 0\n\
         \n\
         value: Bytes -> Nat -> Nat\n\
         value b i = if i >= bytes/len b then i else if at b i == 91 then items b i else i + 1\n\
         \n\
         items: Bytes -> Nat -> Nat\n\
         items b i = if i >= bytes/len b then i else if at b i == 93 then i + 1 else value b (i + 1)\n\
         \n\
         main: Int\n\
         main = 0\n",
    );
}

#[test]
fn a_three_way_cursor_cycle_is_total() {
    // A three-member cycle, each step advancing the cursor.
    accepts(
        "mutual-three",
        "import data/bytes as bytes\n\
         at: Bytes -> Nat -> Nat\n\
         at b i = if i < bytes/len b then bytes/get b i else 0\n\
         \n\
         sa: Bytes -> Nat -> Nat\n\
         sa b i = if i >= bytes/len b then i else if at b i == 1 then sb b (i + 1) else i\n\
         \n\
         sb: Bytes -> Nat -> Nat\n\
         sb b i = if i >= bytes/len b then i else if at b i == 2 then sc b (i + 1) else i\n\
         \n\
         sc: Bytes -> Nat -> Nat\n\
         sc b i = if i >= bytes/len b then i else if at b i == 3 then sa b (i + 1) else i\n\
         \n\
         main: Int\n\
         main = 0\n",
    );
}

#[test]
fn a_mutual_pair_that_never_advances_is_refused() {
    // No measure exists: both calls keep the cursor.
    rejects(
        "mutual-stuck",
        "import data/bytes as bytes\n\
         at: Bytes -> Nat -> Nat\n\
         at b i = if i < bytes/len b then bytes/get b i else 0\n\
         \n\
         ping: Bytes -> Nat -> Nat\n\
         ping b i = if i >= bytes/len b then i else if at b i == 97 then pong b i else i\n\
         \n\
         pong: Bytes -> Nat -> Nat\n\
         pong b i = if i >= bytes/len b then i else if at b i == 98 then ping b i else i\n\
         \n\
         main: Int\n\
         main = 0\n",
        REFUSED,
    );
}

#[test]
fn a_mutual_pair_that_moves_both_ways_is_refused() {
    // One member advances and the other retreats.
    rejects(
        "mutual-seesaw",
        "import data/bytes as bytes\n\
         at: Bytes -> Nat -> Nat\n\
         at b i = if i < bytes/len b then bytes/get b i else 0\n\
         \n\
         fwd: Bytes -> Nat -> Nat\n\
         fwd b i = if i >= bytes/len b then i else back b (i + 1)\n\
         \n\
         back: Bytes -> Nat -> Nat\n\
         back b i = if i >= bytes/len b then i else if i == 0 then i else fwd b (i - 1)\n\
         \n\
         main: Int\n\
         main = 0\n",
        REFUSED,
    );
}

#[test]
fn clauses_may_not_each_pick_their_own_measure() {
    // The first clause lowers `j` and the second lowers `i`, each raising
    // the other: `seesaw 0 5` calls `seesaw 1 4`, which calls `seesaw 0 5`.
    // One measure must serve every clause.
    rejects(
        "seesaw",
        "seesaw: Nat -> Nat -> Nat\n\
         seesaw 0 j = if j > 0 then seesaw 1 (j - 1) else 0\n\
         seesaw i j = if i > 0 then seesaw (i - 1) (j + 1) else 0\n\
         \n\
         main: Int\n\
         main = 0\n",
        REFUSED,
    );
}

#[test]
fn a_bound_recomputed_each_iteration_is_no_bound() {
    // `n` is a different value on every call, so `n - i` measures nothing:
    // `i < i * i + 1` always holds.
    rejects(
        "moving-bound",
        "chase: Nat -> Nat\n\
         chase i =\n\
         \x20 let n = i * i + 1 in\n\
         \x20 if i < n then chase (i + 1) else i\n\
         \n\
         main: Int\n\
         main = 0\n",
        REFUSED,
    );
}

// ------------------------------------------ descent through combinators

#[test]
fn recursion_through_any_descends() {
    // `any` hands its callback elements of `kids` and nothing else, so the
    // recursive call is on a strict subterm of `t`.
    accepts(
        "any-lambda",
        "import data/list (any)\n\
         data Tree\n\
         \x20 | Leaf: Nat -> Tree\n\
         \x20 | Node: List Tree -> Tree\n\
         \n\
         has: Nat -> Tree -> Bool\n\
         has n t = case t of\n\
         \x20 Leaf m -> m == n\n\
         \x20 Node kids -> any (\\k -> has n k) kids\n\
         \n\
         main: Int\n\
         main = 0\n",
    );
}

#[test]
fn recursion_through_a_partially_applied_callback_descends() {
    // The callback is the recursive function itself, applied to all but the
    // element.
    accepts(
        "any-eta",
        "import data/list (any)\n\
         data Tree\n\
         \x20 | Leaf: Nat -> Tree\n\
         \x20 | Node: List Tree -> Tree\n\
         \n\
         has: Nat -> Tree -> Bool\n\
         has n t = case t of\n\
         \x20 Leaf m -> m == n\n\
         \x20 Node kids -> any (has n) kids\n\
         \n\
         main: Int\n\
         main = 0\n",
    );
}

#[test]
fn recursion_through_filter_and_concat_map_descends() {
    // Two more combinators of the same shape.
    accepts(
        "filter-concat",
        "import data/list (concat-map, filter)\n\
         data Tree\n\
         \x20 | Leaf: Nat -> Tree\n\
         \x20 | Node: List Tree -> Tree\n\
         \n\
         leaves: Tree -> List Nat\n\
         leaves t = case t of\n\
         \x20 Leaf m -> [m]\n\
         \x20 Node kids -> concat-map (\\k -> leaves k) kids\n\
         \n\
         bare: Tree -> Bool\n\
         bare t = case t of\n\
         \x20 Leaf m -> False\n\
         \x20 Node kids -> case filter (\\k -> bare k) kids of\n\
         \x20   Nil -> True\n\
         \x20   Cons _ _ -> False\n\
         \n\
         main: Int\n\
         main = 0\n",
    );
}

#[test]
fn a_callback_that_ignores_its_element_does_not_descend() {
    // The recursive call is on `t` again, not on the element.
    rejects(
        "any-stuck",
        "import data/list (any)\n\
         data Tree\n\
         \x20 | Leaf: Nat -> Tree\n\
         \x20 | Node: List Tree -> Tree\n\
         \n\
         bad: Tree -> Bool\n\
         bad t = case t of\n\
         \x20 Leaf m -> True\n\
         \x20 Node kids -> any (\\k -> bad t) kids\n\
         \n\
         main: Int\n\
         main = 0\n",
        REFUSED,
    );
}

#[test]
fn a_module_s_own_fold_is_not_trusted() {
    // Only the base library's combinators are known to pass elements. This
    // `foldr` hands its callback the whole node again.
    rejects(
        "own-foldr",
        "data Tree\n\
         \x20 | Leaf: Nat -> Tree\n\
         \x20 | Node: List Tree -> Tree\n\
         \n\
         foldr: (Tree -> Nat -> Nat) -> Nat -> List Tree -> Nat\n\
         foldr f z xs = f (Node xs) z\n\
         \n\
         spin: Tree -> Nat\n\
         spin t = case t of\n\
         \x20 Leaf n -> n\n\
         \x20 Node kids -> foldr (\\k acc -> spin k) 0 kids\n\
         \n\
         main: Int\n\
         main = 0\n",
        REFUSED,
    );
}

#[test]
fn a_bound_with_a_step_of_room_bounds_a_wrapping_counter() {
    // `16 <= n` makes `wrapping-sub-i64 n 16` the exact difference, so the
    // guard keeps `i + 16` inside `n` and the gap to `n` shrinks.
    accepts(
        "wrap-room",
        "import data/machine (WrappingAddI64, WrappingSubI64)\n\
         \n\
         blocks: I64 -> I64 -> Bool\n\
         blocks n i =\n\
         \x20 if 16 <= n && i <= wrapping-sub-i64 n 16 then blocks n (wrapping-add-i64 i 16)\n\
         \x20 else False\n\
         \n\
         main: Int\n\
         main = 0\n",
    );
}

#[test]
fn a_wrapping_counter_with_no_room_below_the_top_is_refused() {
    // `i <= n` leaves no room: at `n` near the top of `I64` the step wraps
    // and the guard holds again.
    rejects(
        "wrap-no-room",
        "import data/machine (WrappingAddI64)\n\
         \n\
         blocks: I64 -> I64 -> Bool\n\
         blocks n i = if i <= n then blocks n (wrapping-add-i64 i 16) else False\n\
         \n\
         main: Int\n\
         main = 0\n",
        REFUSED,
    );
}

#[test]
fn a_binary_search_halves_its_interval() {
    // The midpoint is a quotient inside a sum; both halves are smaller.
    accepts(
        "bsearch",
        "import data/bytes as bytes\n\
         at: Bytes -> Nat -> Nat\n\
         at b i = if i < bytes/len b then bytes/get b i else 0\n\
         \n\
         bsearch: Bytes -> Nat -> Nat -> Nat -> Nat\n\
         bsearch b key lo hi =\n\
         \x20 if lo >= hi then lo\n\
         \x20 else\n\
         \x20   let mid = lo + (hi - lo) / 2 in\n\
         \x20   if at b mid < key then bsearch b key (mid + 1) hi\n\
         \x20   else bsearch b key lo mid\n\
         \n\
         main: Int\n\
         main = 0\n",
    );
}

#[test]
fn a_binary_search_that_keeps_its_midpoint_is_refused() {
    // `bsearch b key mid hi` with `mid == lo` (an interval of one) is the
    // same call again.
    rejects(
        "bsearch-stuck",
        "import data/bytes as bytes\n\
         at: Bytes -> Nat -> Nat\n\
         at b i = if i < bytes/len b then bytes/get b i else 0\n\
         \n\
         bsearch: Bytes -> Nat -> Nat -> Nat -> Nat\n\
         bsearch b key lo hi =\n\
         \x20 if lo >= hi then lo\n\
         \x20 else\n\
         \x20   let mid = lo + (hi - lo) / 2 in\n\
         \x20   if at b mid < key then bsearch b key mid hi\n\
         \x20   else bsearch b key lo mid\n\
         \n\
         main: Int\n\
         main = 0\n",
        REFUSED,
    );
}

#[test]
fn a_machine_word_search_with_a_midpoint_that_cannot_wrap_is_total() {
    // `low + (high - low) / 2` on `U32`: the subtraction is exact under
    // `low < high`, and the sum stays below `high` because the quotient is at
    // most the difference, so neither step wraps.
    accepts(
        "word-search",
        "import data/machine\n\
         \n\
         look: U32 -> U32\n\
         look i = bit-and-u32 i 255\n\
         \n\
         search: U32 -> U32 -> U32 -> U32\n\
         search low high byte = if lt-u32 low high then\n\
         \x20 let middle = wrapping-add-u32 low (wrapping-shr-u32 (wrapping-sub-u32 high low) 1) in\n\
         \x20 if le-u32 byte (look middle) then search low middle byte\n\
         \x20 else search (wrapping-add-u32 middle 1) high byte\n\
         \x20 else low\n\
         \n\
         main: Int\n\
         main = 0\n",
    );
}

#[test]
fn a_machine_word_search_that_keeps_its_midpoint_is_refused() {
    rejects(
        "word-search-stuck",
        "import data/machine\n\
         \n\
         look: U32 -> U32\n\
         look i = bit-and-u32 i 255\n\
         \n\
         search: U32 -> U32 -> U32 -> U32\n\
         search low high byte = if lt-u32 low high then\n\
         \x20 let middle = wrapping-add-u32 low (wrapping-shr-u32 (wrapping-sub-u32 high low) 1) in\n\
         \x20 if le-u32 byte (look middle) then search low middle byte\n\
         \x20 else search middle high byte\n\
         \x20 else low\n\
         \n\
         main: Int\n\
         main = 0\n",
        REFUSED,
    );
}

#[test]
fn a_midpoint_whose_sum_may_wrap_is_no_midpoint() {
    // `(low + high) / 2` on `U32` wraps for large bounds, and the wrapped
    // value need not lie between them.
    rejects(
        "word-search-wrapping-sum",
        "import data/machine\n\
         \n\
         look: U32 -> U32\n\
         look i = bit-and-u32 i 255\n\
         \n\
         search: U32 -> U32 -> U32 -> U32\n\
         search low high byte = if lt-u32 low high then\n\
         \x20 let middle = wrapping-shr-u32 (wrapping-add-u32 low high) 1 in\n\
         \x20 if le-u32 byte (look middle) then search low middle byte\n\
         \x20 else search (wrapping-add-u32 middle 1) high byte\n\
         \x20 else low\n\
         \n\
         main: Int\n\
         main = 0\n",
        REFUSED,
    );
}

#[test]
fn a_refined_result_summarises_the_callee() {
    // `step`'s checked result type says the cursor moved; the loop needs
    // nothing else about it.
    accepts(
        "refined-step",
        "step: (i: Nat) -> { r: Nat | i < r }\n\
         step i = i + 1\n\
         \n\
         walk: Nat -> Nat -> Nat\n\
         walk n i = if i >= n then i else walk n (step i)\n\
         \n\
         main: Int\n\
         main = 0\n",
    );
}

#[test]
fn a_refined_result_that_may_stand_still_is_refused() {
    rejects(
        "refined-still",
        "step: (i: Nat) -> { r: Nat | i <= r }\n\
         step i = i\n\
         \n\
         walk: Nat -> Nat -> Nat\n\
         walk n i = if i >= n then i else walk n (step i)\n\
         \n\
         main: Int\n\
         main = 0\n",
        REFUSED,
    );
}

#[test]
fn a_refined_width_inside_an_option_advances_the_cursor() {
    // The decoder shape: the callee returns how far to move, and its type
    // says that is at least one.
    accepts(
        "refined-width",
        "import data/bytes as bytes\n\
         step: (b: Bytes) -> (i: Nat) -> Option (Nat, { w: Nat | 1 <= w })\n\
         step b i = if i < bytes/len b then Some (bytes/get b i, 1) else None\n\
         \n\
         walk: Bytes -> Nat -> Nat -> Nat\n\
         walk b i acc =\n\
         \x20 if i >= bytes/len b then acc\n\
         \x20 else case step b i of\n\
         \x20   None -> acc\n\
         \x20   Some (c, width) -> walk b (i + width) (acc + c)\n\
         \n\
         main: Int\n\
         main = 0\n",
    );
}

#[test]
fn a_width_that_may_be_zero_does_not_advance_the_cursor() {
    rejects(
        "refined-width-zero",
        "import data/bytes as bytes\n\
         step: (b: Bytes) -> (i: Nat) -> Option (Nat, { w: Nat | 0 <= w })\n\
         step b i = if i < bytes/len b then Some (bytes/get b i, 0) else None\n\
         \n\
         walk: Bytes -> Nat -> Nat -> Nat\n\
         walk b i acc =\n\
         \x20 if i >= bytes/len b then acc\n\
         \x20 else case step b i of\n\
         \x20   None -> acc\n\
         \x20   Some (c, width) -> walk b (i + width) (acc + c)\n\
         \n\
         main: Int\n\
         main = 0\n",
        REFUSED,
    );
}

#[test]
fn a_width_that_stays_inside_the_buffer_bounds_the_walk() {
    // No guard in the loop at all: the callee's type says the width is at
    // least one and that the cursor plus the width stays inside the buffer,
    // so the room left in the buffer is the measure. The caller's names are
    // not the callee's.
    accepts(
        "cursor-bounded",
        "import data/bytes as bytes\n\
         step: (b: Bytes) -> (i: Nat) -> Option (Nat, { w: Nat | 1 <= w && i + w <= bytes/len b })\n\
         step b i = if i < bytes/len b then Some (bytes/get b i, 1) else None\n\
         \n\
         walk: Bytes -> Nat -> Nat -> Nat\n\
         walk buf pos acc = case step buf pos of\n\
         \x20 None -> acc\n\
         \x20 Some (c, width) -> walk buf (pos + width) (acc + c)\n\
         \n\
         main: Int\n\
         main = 0\n",
    );
}

#[test]
fn a_width_bounded_by_another_buffer_does_not_bound_the_walk() {
    // The width fits `other`, and says nothing of where `pos` is in `buf`.
    rejects(
        "cursor-other-buffer",
        "import data/bytes as bytes\n\
         step: (b: Bytes) -> (i: Nat) -> Option (Nat, { w: Nat | 1 <= w && i + w <= bytes/len b })\n\
         step b i = if i < bytes/len b then Some (bytes/get b i, 1) else None\n\
         \n\
         walk: Bytes -> Bytes -> Nat -> Nat -> Nat\n\
         walk buf other pos acc = case step other 0 of\n\
         \x20 None -> acc\n\
         \x20 Some (c, width) -> walk buf other (pos + width) (acc + c)\n\
         \n\
         main: Int\n\
         main = 0\n",
        REFUSED,
    );
}

#[test]
fn a_callee_s_promise_is_about_the_arguments_it_was_given() {
    // The callee's `i` is the caller's `j`. Read by name, the promise would
    // bound the caller's own `i`, which nothing bounds.
    rejects(
        "cursor-captured",
        "import data/bytes as bytes\n\
         step: (b: Bytes) -> (skip: Nat) -> (i: Nat) -> Option (Nat, { w: Nat | 1 <= w && i + w <= bytes/len b })\n\
         step b skip i = if i < bytes/len b then Some (bytes/get b i + skip, 1) else None\n\
         \n\
         walk: Bytes -> Nat -> Nat -> Nat -> Nat\n\
         walk b i j acc = case step b i j of\n\
         \x20 None -> acc\n\
         \x20 Some (c, width) -> walk b (i + width) j (acc + c)\n\
         \n\
         main: Int\n\
         main = 0\n",
        REFUSED,
    );
}

#[test]
fn a_width_stated_in_the_wrong_branch_is_not_believed() {
    // The promise has to hold where the value is built: past the end of the
    // buffer there is no room for a width of one.
    rejects(
        "cursor-wrong-branch",
        "import data/bytes as bytes\n\
         step: (b: Bytes) -> (i: Nat) -> Option (Nat, { w: Nat | 1 <= w && i + w <= bytes/len b })\n\
         step b i = if i < bytes/len b then None else Some (0, 1)\n\
         \n\
         main: Int\n\
         main = 0\n",
        "(i + 1) <= (data/bytes.len b)",
    );
}

#[test]
fn a_computed_width_is_checked_where_the_pair_is_built() {
    // The width is a variable, not a literal: the pair's second component
    // is checked against its refinement with the branch facts around it.
    accepts(
        "cursor-computed-width",
        "import data/bytes as bytes\n\
         wide: Nat -> Nat\n\
         wide x = if x < 128 then 1 else if x < 192 then 0 else 2\n\
         \n\
         step: (b: Bytes) -> (i: Nat) -> Option (Nat, { w: Nat | 1 <= w && i + w <= bytes/len b })\n\
         step b i =\n\
         \x20 if i >= bytes/len b then None\n\
         \x20 else\n\
         \x20   let x = bytes/get b i in\n\
         \x20   let w = wide x in\n\
         \x20   if w == 0 then None\n\
         \x20   else if i + w > bytes/len b then None\n\
         \x20   else Some (x, w)\n\
         \n\
         walk: Bytes -> Nat -> Nat -> Nat\n\
         walk buf pos acc = case step buf pos of\n\
         \x20 None -> acc\n\
         \x20 Some (c, width) -> walk buf (pos + width) (acc + c)\n\
         \n\
         main: Int\n\
         main = 0\n",
    );
}

#[test]
fn a_computed_width_with_no_bound_check_is_not_believed() {
    rejects(
        "cursor-computed-unbounded",
        "import data/bytes as bytes\n\
         wide: Nat -> Nat\n\
         wide x = if x < 128 then 1 else if x < 192 then 0 else 2\n\
         \n\
         step: (b: Bytes) -> (i: Nat) -> Option (Nat, { w: Nat | 1 <= w && i + w <= bytes/len b })\n\
         step b i =\n\
         \x20 if i >= bytes/len b then None\n\
         \x20 else\n\
         \x20   let x = bytes/get b i in\n\
         \x20   let w = wide x in\n\
         \x20   if w == 0 then None\n\
         \x20   else Some (x, w)\n\
         \n\
         walk: Bytes -> Nat -> Nat -> Nat\n\
         walk buf pos acc = case step buf pos of\n\
         \x20 None -> acc\n\
         \x20 Some (c, width) -> walk buf (pos + width) (acc + c)\n\
         \n\
         main: Int\n\
         main = 0\n",
        "needs `Dec` evidence",
    );
}

#[test]
fn a_checked_step_climbs_to_the_top_of_its_carrier() {
    // `Some next` is the exact sum, and the sum stops at the top of `I64`.
    accepts(
        "checked-climb",
        "import data/int as int\n\
         climb: Int -> I64 -> I64\n\
         climb c e =\n\
         \x20 if eq-i64 (int/cmp c 0) 0 then\n\
         \x20   case checked-add-i64 e 1 of\n\
         \x20     Some next -> climb c next\n\
         \x20     None -> e\n\
         \x20 else e\n\
         \n\
         main: Int\n\
         main = 0\n",
    );
}

#[test]
fn a_checked_step_of_nothing_does_not_climb() {
    rejects(
        "checked-still",
        "import data/int as int\n\
         climb: Int -> I64 -> I64\n\
         climb c e =\n\
         \x20 if eq-i64 (int/cmp c 0) 0 then\n\
         \x20   case checked-add-i64 e 0 of\n\
         \x20     Some next -> climb c next\n\
         \x20     None -> e\n\
         \x20 else e\n\
         \n\
         main: Int\n\
         main = 0\n",
        REFUSED,
    );
}

#[test]
fn a_module_s_own_checked_add_is_not_the_exact_sum() {
    // Only the base library's `checked-add-i64` is known to answer the sum.
    rejects(
        "checked-own",
        "checked-add-i64: I64 -> I64 -> Option I64\n\
         checked-add-i64 x y = Some x\n\
         \n\
         climb: I64 -> I64\n\
         climb e = case checked-add-i64 e 1 of\n\
         \x20 Some next -> climb next\n\
         \x20 None -> e\n\
         \n\
         main: Int\n\
         main = 0\n",
        REFUSED,
    );
}
