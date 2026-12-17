//! Refinement obligations at a call read through the calls in its
//! arguments. A saturated call of a pure global is one index term
//! wherever it is spelled, and its declared result refinement is a fact
//! about that term. The negatives keep what makes this sound: the callee's
//! refinement must imply the obligation, an effectful call is no term,
//! a local that shadows a refined global carries no refinement, and a
//! fact about buffer contents does not survive a write to the buffer,
//! whether it is held, handed through a call, or kept in data.

mod common;

fn expect_checks(name: &str, source: &str) {
    if let Err(error) = common::source_frontend::check_sources(source, name) {
        panic!("{name}: expected the program to check, got: {error}");
    }
}

fn expect_refused(name: &str, source: &str, needles: &[&str]) {
    match common::source_frontend::check_sources(source, name) {
        Ok(()) => panic!("{name}: expected a refusal, but the program checked"),
        Err(error) => {
            for needle in needles {
                assert!(error.contains(needle), "{name}: expected `{needle}` in: {error}");
            }
        }
    }
}

/// The `text/regex` encoder: the byte written is `nat-rem` of a call, and
/// the opcode reader is defined after its caller, as in the library.
#[test]
fn a_remainder_of_a_call_is_bounded_by_its_divisor() {
    expect_checks("regex-shape", common::cinch_corpus::source("refinement_call_arguments", "a_remainder_of_a_call_is_bounded_by_its_divisor"));
}

/// The YAML state readers of `text/yaml`: `y-line-end` scans the buffer's
/// contents, and its result refinement names the buffer through `y-src`.
fn ystate_src() -> &'static str { common::cinch_corpus::source("refinement_call_arguments", "ystate") }

#[test]
fn a_callee_result_refinement_discharges_an_obligation_over_the_same_call() {
    expect_checks("yaml-inline", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_callee_result_refinement_discharges_an_obligation_over_the_same_call"), &[("_n_YSTATE", &(ystate_src()).to_string())]));
    expect_checks("yaml-repeated", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_callee_result_refinement_discharges_an_obligation_over_the_same_call_2"), &[("_n_YSTATE", &(ystate_src()).to_string())]));
}

#[test]
fn a_callee_result_refinement_that_does_not_imply_the_obligation_is_refused() {
    expect_refused("yaml-weaker-refinement", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_callee_result_refinement_that_does_not_imply_the_obligation_is_refused"), &[("_n_YSTATE", &(ystate_src()).to_string())]), &["(yaml-weaker-refinement.y-line-past s) <=", "needs `Dec` evidence"]);
}

/// Two evaluations of an effectful call are two values: neither is an
/// index term, so `tick () <= tick ()` is not a reflexive fact.
#[test]
fn an_effectful_call_argument_is_not_an_index_term() {
    expect_refused("effectful-argument", common::cinch_corpus::source("refinement_call_arguments", "an_effectful_call_argument_is_not_an_index_term"), &["(effectful-argument.next x) <= (effectful-argument.next x)", "needs `Dec` evidence"]);
}

/// A local named like the refined global is a different function: the
/// global's result refinement says nothing about it.
#[test]
fn a_local_shadowing_a_refined_global_carries_no_refinement() {
    expect_refused("shadowing-local", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_local_shadowing_a_refined_global_carries_no_refinement"), &[("_n_YSTATE", &(ystate_src()).to_string())]), &["(y-line-end s) <=", "needs `Dec` evidence"]);
}

/// A fact over a call that reads no buffer contents survives a write to
/// the buffer: the fact exists and is used. The same shape over a call
/// that does read the contents, through a function value, is refused,
/// whether the program releases checked bodies or retains them.
#[test]
fn a_content_fact_does_not_survive_a_write() {
    expect_checks("record-reader-across-write", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_content_fact_does_not_survive_a_write"), &[("_n_YSTATE", &(ystate_src()).to_string())]));
    for (name, retention) in [
        ("function-value-reader-across-write", ""),
        ("function-value-reader-retained", retain_bodies_src()),
    ] {
        expect_refused(name, &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_content_fact_does_not_survive_a_write_2"), &[("_n_HIGHER_ORDER", &(higher_order_src()).to_string()), ("_n_retention", &(retention).to_string())]), &[&format!("({name}.ap rd 0) <= 3"), "needs `Dec` evidence"]);
    }
}

/// A byte reader passed as a function value and applied by a pure callee.
fn higher_order_src() -> &'static str { common::cinch_corpus::source("refinement_call_arguments", "higher_order") }

/// A `proof` declaration makes the program retain every checked body, so
/// a callee's own scan, not the verdict recorded for a released body,
/// decides what a call of it reads. That scan covers no more arguments
/// than the callee takes: `ap f = f` reads nothing, `ap rd 0` reads what
/// `rd` reads.
fn retain_bodies_src() -> &'static str { common::cinch_corpus::source("refinement_call_arguments", "retain_bodies") }

/// A pure callee that applies a function it is given (by returning it to
/// an over-application, or through another pure callee) reads whatever
/// that function reads; its own body shows no read.
#[test]
fn a_callee_applying_a_function_value_observes_what_it_applies() {
    for (name, wrap, retention) in [
        ("wrap-ap", "wrap g = ap g 0", ""),
        ("wrap-ident", "wrap g = ident g 0", ""),
        ("wrap-ap-retained", "wrap g = ap g 0", retain_bodies_src()),
        ("wrap-ident-retained", "wrap g = ident g 0", retain_bodies_src()),
    ] {
        expect_refused(name, &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_callee_applying_a_function_value_observes_what_it_applies"), &[("_n_HIGHER_ORDER", &(higher_order_src()).to_string()), ("_n_retention", &(retention).to_string()), ("_n_wrap", &(wrap).to_string())]), &[&format!("({name}.wrap rd) <= 3"), "needs `Dec` evidence"]);
    }
}

/// A class dictionary is a runtime parameter of its callee but never a
/// visible argument of an index application: `ap2 rd 0` over `ap2 f = f`
/// supplies one argument more than the definition takes, and `ap2`'s
/// result after its one visible parameter is a function.
#[test]
fn a_constrained_callee_counts_only_its_visible_parameters() {
    for (name, retention) in [("constrained-over-applied", ""), ("constrained-over-applied-retained", retain_bodies_src())] {
        expect_refused(name, &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_constrained_callee_counts_only_its_visible_parameters"), &[("_n_retention", &(retention).to_string())]), &[&format!("({name}.ap2 @(Nat)"), "rd 0) <= 3", "needs `Dec` evidence"]);
    }
}

/// A callee's result refinement holds only of calls that ran under its
/// preconditions: not of a call the other side of `&&` or `||` skipped.
#[test]
fn a_result_refinement_needs_the_call_to_have_run() {
    for (name, body) in [
        ("skipped-by-and", "probe n = if 0 < n && pos-witness n <= 3 then 0 else need-pos n"),
        ("skipped-by-or", "probe n = if n == 0 || pos-witness n <= 3 then need-pos n else 0"),
    ] {
        expect_refused(name, &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_result_refinement_needs_the_call_to_have_run"), &[("_n_body", &(body).to_string())]), &["the obligation `0 < n`", "needs `Dec` evidence"]);
    }
}

/// A precondition that admits a callee's result fact is read like any
/// other evidence. Stated about a mutable cell before a write, it admits
/// nothing after it: with `m = 5` and `p = q = 0` the write passes `0`.
#[test]
fn a_result_fact_admitted_by_stale_evidence_is_refused() {
    let source = |write: &str| common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_result_fact_admitted_by_stale_evidence_is_refused"), &[("_n_write", &(write).to_string())]);
    expect_checks("precondition-without-write", &source("()"));
    expect_refused("precondition-across-write", &source("refSet m 0"), &["stale evidence", "invalidated by the write"]);
}

/// Readers of a buffer that an index term reaches through a field, a
/// thunk or a codata observation.
fn readers_src() -> &'static str { common::cinch_corpus::source("refinement_call_arguments", "readers") }

/// The write the reader tests cross.
const BUFFER_WRITE: &str = "(if 0 < bytes-len b then bytes-set b 0 200 else ())";

/// A field of a call's result and a forced thunk a call returns are read
/// through the call, and each observation of a codata value runs a
/// closure over what it captured (`xs.hd` reads the buffer `mk b` holds
/// at every observation): evidence about any of them does not survive a
/// write to the buffer. Without the write, the evidence discharges a
/// precondition that names the field or the observation. The forced
/// reading has no such precondition, and re-reading it in an argument
/// passes the buffer to `lz` again, so only the write is shown for it.
#[test]
fn a_projected_forced_or_observed_reader_does_not_survive_a_write() {
    for (name, body) in [
        ("projected-reader", "case decide ((rd b).v <= 3) of
  Yes w -> let u = {write} in need-field b
  No _ -> 0"),
        ("observed-reader", "let xs = mk b in case decide (xs.hd <= 3) of
  Yes w -> let u = {write} in need-observed xs
  No _ -> 0"),
    ] {
        expect_checks(&format!("{name}-without-write"), &reader_probe(body, "()"));
        expect_refused(&format!("{name}-across-write"), &reader_probe(body, BUFFER_WRITE), &["stale evidence"]);
    }
    expect_refused("forced-reader-across-write", &reader_probe("case decide (force (lz b) <= 3) of
  Yes w -> let u = {write} in need (force (lz b))
  No _ -> 0", BUFFER_WRITE), &["stale evidence", "`$byte-content`"]);
}

/// A buffer reader, and a function that needs a proof about it.
fn buffer_proof_src() -> &'static str { common::cinch_corpus::source("refinement_call_arguments", "buffer_proof") }

/// A hypothesis that is an implication, an equivalence, a quantified
/// statement or a defined proposition about a buffer's contents reads the
/// buffer as a comparison does. After a write it proves nothing (`by
/// grind` applies the implication to the antecedent `p`, or instantiates
/// the quantifier) and cannot be passed on; without the write it can. The
/// antecedent is a proof parameter because a branch on `0 < bytes-len b`
/// would itself be a call, which already ends any byte-content fact.
#[test]
fn a_compound_hypothesis_about_a_buffer_does_not_survive_a_write() {
    for (name, hypothesis, using) in [
        ("implication-applied", "0 < bytes-len b ==> rd0 b <= 3", "need-rd-proof b (by grind)"),
        ("implication-passed", "0 < bytes-len b ==> rd0 b <= 3", "pass-on b h"),
        ("equivalence-passed", "rd0 b <= 3 <-> True", "pass-on b h"),
        ("quantified-applied", "forall (i: Nat). rd0 b <= 3", "need-rd-proof b (by grind)"),
        ("defined-passed", "Small b", "pass-on b h"),
    ] {
        let source = |write: &str| common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_compound_hypothesis_about_a_buffer_does_not_survive_a_write"), &[("_n_BUFFER_PROOF", &(buffer_proof_src()).to_string()), ("_n_hypothesis", &(hypothesis).to_string()), ("_n_write", &(write).to_string()), ("_n_using", &(using).to_string())]);
        expect_checks(&format!("{name}-without-write"), &source("()"));
        expect_refused(&format!("{name}-across-write"), &source(BUFFER_WRITE), &["stale evidence", "`$byte-content`"]);
    }
}

/// A proof about `force t` for a `Later` parameter `t` never forced `t`,
/// so it says nothing about what forcing `t` after a write reads. No
/// accepted program reaches that: in a type, `force t` is the builtin
/// applied to `t`, a call that counts as a reader, so passing the proof on
/// after a write is refused; in a body, `force t` is a forced index term,
/// a different proposition that the proof does not state; and a caller
/// with a fact about the delayed body cannot supply the proof, since the
/// builtin application does not reduce. These refusals are pinned: a
/// change to any of them must keep a forced thunk a reader.
#[test]
fn a_proof_about_a_forced_parameter_does_not_survive_a_write() {
    let source = |write: &str, using: &str, caller: &str| common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_proof_about_a_forced_parameter_does_not_survive_a_write"), &[("_n_BUFFER_PROOF", &(buffer_proof_src()).to_string()), ("_n_write", &(write).to_string()), ("_n_using", &(using).to_string()), ("_n_caller", &(caller).to_string())]);
    expect_refused("forced-parameter-passed", &source(BUFFER_WRITE, "pass-on t w", ""), &["stale evidence", "`$byte-content`"]);
    expect_refused("forced-parameter-needed", &source(BUFFER_WRITE, "need (force t)", ""),
        &["`w` is evidence of `(force t) <= 3`, not of `(force t) <= 3`"]);
    expect_refused("forced-parameter-supplied", &source("()", "pass-on t w", common::cinch_corpus::source("refinement_call_arguments", "a_proof_about_a_forced_parameter_does_not_survive_a_write_2")), &["index mismatch", "not of `(force (delay"]);
}

/// `probe b = {body}` over the readers, with `{write}` in the body replaced.
fn reader_probe(body: &str, write: &str) -> String {
    common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "reader_probe"), &[("_n_READERS", &(readers_src()).to_string()), ("_p0", &(body.replace("{write}", write)).to_string())])
}

/// A decision about a codata observation held across a write does not
/// yield evidence after it. The decision's type, `Dec (xs.hd <= 3)`, is
/// judged with no local `xs` in scope, so the observation is recognised
/// by its name among the codata types' observations, and the decision
/// carries the epoch at which it was made.
#[test]
fn a_decision_about_an_observation_does_not_survive_a_write() {
    let body = "let xs = mk b in
  let d = decide (xs.hd <= 3) in
  let u = {write} in
  case d of
    Yes w -> need-observed xs
    No _ -> 0";
    expect_checks("held-decision-without-write", &reader_probe(body, "()"));
    expect_refused("held-decision-across-write", &reader_probe(body, BUFFER_WRITE),
        &["stale evidence", "`$byte-content`"]);
}

/// A field of a forced thunk reads what forcing the thunk reads.
#[test]
fn a_field_of_a_forced_thunk_does_not_survive_a_write() {
    expect_refused("forced-field-across-write", &reader_probe("case decide ((force (lzp b)).v <= 3) of
  Yes w -> let u = {write} in need ((force (lzp b)).v)
  No _ -> 0", BUFFER_WRITE), &["stale evidence", "`$byte-content`"]);
}

/// A local data record's field is the value stored when the record was
/// built, so evidence about it survives a write to the buffer it was read
/// from: only calls, forced thunks and codata observations read.
#[test]
fn a_field_of_a_local_record_survives_a_write() {
    expect_checks("record-field-across-write", &reader_probe("let r = rd b in case decide (r.v <= 3) of
  Yes w -> let u = {write} in need-record r
  No _ -> 0", BUFFER_WRITE));
}

/// The `text/digest` allocation. A call's result refinement is a fact on
/// the path that evaluated the call: the first arm's `bytes-len out ==
/// nat-from-i64 total` is not demanded of the second arm, where
/// `nat-from-i64 total` never ran (its precondition fails there), and the
/// `if` is a `Bytes`. In either arm order, and with a converter that
/// states no result relation, so that no fact about the unevaluated call
/// could make the second arm's facts contradictory.
#[test]
fn a_result_refinement_is_not_demanded_of_the_other_arm() {
    for (name, choice) in [
        ("allocate-first", "if 0 <= total then bytes-new (nat-from-i64 total) else bytes-new 0"),
        ("allocate-second", "if total < 0 then bytes-new 0 else bytes-new (nat-from-i64 total)"),
        ("allocate-unrelated", "if 0 <= total then bytes-new (to-nat total) else bytes-new 0"),
    ] {
        expect_checks(name, &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_result_refinement_is_not_demanded_of_the_other_arm"), &[("_n_choice", &(choice).to_string())]));
    }
}

/// An inferred `if` keeps the conjuncts of its first arm's refinement that
/// hold of its second arm's value too, stated by that value's refinement
/// (a `let` has no index reading, so only its type states it) or proved by
/// the facts of its branch, and no other. A binding that states a
/// refinement the second arm does not satisfy is refused, and so is a use
/// that needs one only the first arm has.
#[test]
fn an_if_keeps_the_refinement_both_arms_satisfy() {
    let source = |body: &str| common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "an_if_keeps_the_refinement_both_arms_satisfy"), &[("_n_body", &(body).to_string())]);
    expect_checks("both-arms-state-it",
        &source("let out = if 0 <= total then bytes-new k else (let z = bytes-new k in z) in need-len out k"));
    expect_checks("branch-facts-prove-it",
        &source("if k == 0 then (let out = if 0 <= total then bytes-new k else bytes-new 0 in need-len out k) else 0"));
    for (name, body) in [
        ("one-arm-states-it", "let out = if 0 <= total then bytes-new k else bytes-new 0 in need-len out k"),
        ("branch-facts-refute-it", "if k == 1 then (let out = if 0 <= total then bytes-new k else bytes-new 0 in need-len out k) else 0"),
    ] {
        expect_refused(name, &source(body), &["the obligation `(data/bytes.bytes-len out) == k`", "needs `Dec` evidence"]);
    }
    expect_refused("annotated-binding", &source("let out: { o: Bytes | bytes-len o == k }
      out = if 0 <= total then bytes-new k else bytes-new 0
  in need-len out k"), &["the obligation `(data/bytes.bytes-len (data/bytes.bytes-new 0)) == k`", "needs `Dec` evidence"]);
}

/// The facts that carry a first arm's conjunct over to the second arm are
/// evidence like any other: stated about a mutable cell before a write,
/// they carry nothing after it. The second arm's length is then not the
/// first arm's, and the use that needs it is refused (where it was once
/// demanded of the second arm through the stale fact).
#[test]
fn an_if_keeps_no_refinement_by_stale_facts() {
    let source = |write: &str| common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "an_if_keeps_no_refinement_by_stale_facts"), &[("_n_write", &(write).to_string())]);
    expect_checks("cell-unwritten", &source("()"));
    expect_refused("cell-written", &source("refSet m q"),
        &["the obligation `(data/bytes.bytes-len out) == m`", "needs `Dec` evidence"]);
}

/// The proof a proposition-polymorphic relay hands back: inside `relay`,
/// `h: p` reads nothing, and only the caller knows that `p` is `rd0 b <=
/// 3`. The `Dec p` it receives holds the `w` it passed in, so it is as old
/// as `w`, and the call (which writes `b`) is the write that ends it.
/// Without the write, `relay` touches no buffer and the call ends nothing.
fn relay_src() -> &'static str { common::cinch_corpus::source("refinement_call_arguments", "relay") }

#[test]
fn a_proof_relayed_through_a_writing_call_is_stale() {
    expect_refused("relayed-across-write", &relay_src().replace("{write}", BUFFER_WRITE),
        &["stale evidence", "derived at 10:16", "invalidated by the write at 11:18"]);
    expect_checks("relayed-without-write", &relay_src().replace("{write}", "()"));
}

/// A record that can hold a decision about a buffer.
fn held_src() -> &'static str { common::cinch_corpus::source("refinement_call_arguments", "held") }

/// The relay returning the proof inside data: a pair, a record read by
/// its field or by a pattern, and an option. A field that can hold a
/// decision is as old as the value it is taken from.
#[test]
fn a_proof_relayed_inside_returned_data_is_stale() {
    for (name, received) in [
        ("pair", "case relay-pair b w of
    (n, d) -> (case d of
      Yes w2 -> need-rd-proof b w2
      No _ -> 0)"),
        ("record-field", "case (relay-held b w).d of
    Yes w2 -> need-rd-proof b w2
    No _ -> 0"),
        ("record-pattern", "case relay-held b w of
    Held { n = n, d = d } -> (case d of
      Yes w2 -> need-rd-proof b w2
      No _ -> 0)"),
        ("option", "case relay-some b w of
    Some d -> (case d of
      Yes w2 -> need-rd-proof b w2
      No _ -> 0)
    None -> 0"),
    ] {
        let source = |write: &str| common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_proof_relayed_inside_returned_data_is_stale"), &[("_n_BUFFER_PROOF", &(buffer_proof_src()).to_string()), ("_n_HELD", &(held_src()).to_string()), ("_n_write", &(write).to_string()), ("_n_received", &(received).to_string())]);
        expect_refused(&format!("{name}-relayed-across-write"), &source(BUFFER_WRITE),
            &["stale evidence", "`$byte-content`"]);
        expect_checks(&format!("{name}-relayed-without-write"), &source("()"));
    }
}

/// A relay that calls a function it is given writes whatever that function
/// writes: here a closure over `b`, made before the decision.
#[test]
fn a_proof_relayed_past_a_writing_function_argument_is_stale() {
    expect_refused("relayed-past-writing-closure", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_proof_relayed_past_a_writing_function_argument_is_stale"), &[("_n_BUFFER_PROOF", &(buffer_proof_src()).to_string()), ("_n_BUFFER_WRITE", &(BUFFER_WRITE).to_string())]), &["stale evidence", "`$byte-content`"]);
}

/// A type variable hides a decision from the callee as a proposition
/// variable does: `pass` sees an `a`, and only the caller knows that `a`
/// is `Dec (rd0 b <= 3)`.
#[test]
fn a_decision_relayed_at_a_type_variable_is_stale() {
    expect_refused("decision-at-type-variable", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_decision_relayed_at_a_type_variable_is_stale"), &[("_n_BUFFER_PROOF", &(buffer_proof_src()).to_string()), ("_n_BUFFER_WRITE", &(BUFFER_WRITE).to_string())]), &["stale evidence", "`$byte-content`"]);
}

/// A decision kept in a local pair, option or record is no fresher than
/// when it was stored: opening the value after a write yields nothing.
#[test]
fn a_decision_kept_in_local_data_does_not_survive_a_write() {
    for (name, kept, opened) in [
        ("pair", "let t: (Nat, Dec (rd0 b <= 3)); t = (0, Yes w) in", "case t of
      (n, d) -> (case d of
        Yes w2 -> need-rd-proof b w2
        No _ -> 0)"),
        ("option", "let o: Option (Dec (rd0 b <= 3)); o = Some (Yes w) in", "case o of
      Some d -> (case d of
        Yes w2 -> need-rd-proof b w2
        No _ -> 0)
      None -> 0"),
        ("record", "let r: Held (rd0 b <= 3); r = Held { n = 0, d = Yes w } in", "case r.d of
      Yes w2 -> need-rd-proof b w2
      No _ -> 0"),
    ] {
        let source = |write: &str| common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_decision_kept_in_local_data_does_not_survive_a_write"), &[("_n_BUFFER_PROOF", &(buffer_proof_src()).to_string()), ("_n_HELD", &(held_src()).to_string()), ("_n_kept", &(kept).to_string()), ("_n_write", &(write).to_string()), ("_n_opened", &(opened).to_string())]);
        expect_refused(&format!("{name}-kept-across-write"), &source(BUFFER_WRITE),
            &["stale evidence", "`$byte-content`"]);
        expect_checks(&format!("{name}-kept-without-write"), &source("()"));
    }
}

/// A proof forwarded through calls that touch no buffer is still usable
/// after them (the `named-proof-forwarding` shape, then the same over a
/// proposition about `b`): `forward` sees an `h: p` it cannot read and
/// calls only `take`, so neither call writes and `w` survives both.
#[test]
fn a_proof_forwarded_through_buffer_free_calls_survives_them() {
    let forward = common::cinch_corpus::source("refinement_call_arguments", "a_proof_forwarded_through_buffer_free_calls_survives_them");
    expect_checks("named-proof-forwarding", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_proof_forwarded_through_buffer_free_calls_survives_them_2"), &[("_n_forward", &(forward).to_string())]));
    expect_checks("byte-proof-forwarding", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_proof_forwarded_through_buffer_free_calls_survives_them_3"), &[("_n_BUFFER_PROOF", &(buffer_proof_src()).to_string()), ("_n_forward", &(forward).to_string())]));
}

/// Deferred code runs where it is demanded, observed or forced, not where
/// its body was checked, so a write in it lands between a decision made
/// before that point and a use after it, whether an argument runs it
/// (`f x`, `f xs.hd`, `f (force t)`) or a binding does. A body that
/// touches no buffer runs without ending anything.
#[test]
fn deferred_code_writes_where_it_runs() {
    for (name, deferred, running) in [
        ("memo-demand", "let ~x = (let u = {write} in 7) in", "x"),
        ("codata-observation", "let xs = S { hd = (let u = {write} in 7) } in", "xs.hd"),
        ("forced-thunk", "let t = delay (\\() -> (let u = {write} in 7)) in", "force t"),
    ] {
        for (form, run) in [("argument", format!("f ({running})")), ("binding", running.to_string())] {
            let source = |write: &str| common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "deferred_code_writes_where_it_runs"), &[("_n_BUFFER_PROOF", &(buffer_proof_src()).to_string()), ("_p0", &(deferred.replace("{write}", write)).to_string()), ("_n_run", &(run).to_string())]);
            expect_refused(&format!("{name}-{form}-across-write"), &source(BUFFER_WRITE),
                &["stale evidence", "`$byte-content`"]);
            expect_checks(&format!("{name}-{form}-without-write"), &source("()"));
        }
    }
}

/// An operation runs its handler's clause where it is performed, and the
/// clause's code after `resume` runs once the handled body is done. A
/// write before the resumption lands between a decision and its use after
/// the operation; a write after it lands between a decision the body
/// returns and its use after the `handle`. A handler that touches no
/// buffer ends nothing.
#[test]
fn a_handler_writes_where_its_operations_run() {
    let effect = common::cinch_corpus::source("refinement_call_arguments", "a_handler_writes_where_its_operations_run");
    for (form, performed) in [("argument", "f (ping ())"), ("binding", "ping ()")] {
        let source = |write: &str| common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_handler_writes_where_its_operations_run_2"), &[("_n_BUFFER_PROOF", &(buffer_proof_src()).to_string()), ("_n_effect", &(effect).to_string()), ("_n_performed", &(performed).to_string()), ("_n_write", &(write).to_string())]);
        expect_refused(&format!("before-resume-{form}-across-write"), &source(BUFFER_WRITE),
            &["stale evidence", "`$byte-content`"]);
        expect_checks(&format!("before-resume-{form}-without-write"), &source("()"));
    }
    let after = |write: &str| common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_handler_writes_where_its_operations_run_3"), &[("_n_BUFFER_PROOF", &(buffer_proof_src()).to_string()), ("_n_effect", &(effect).to_string()), ("_n_write", &(write).to_string())]);
    expect_refused("after-resume-across-write", &after(BUFFER_WRITE), &["stale evidence", "`$byte-content`"]);
    expect_checks("after-resume-without-write", &after("()"));
}

/// A list literal at a type with a `FromList` instance calls that
/// instance's `from-list` where the literal is. One that runs the closures
/// it is given writes what they write (and is a write whatever they do,
/// since a closure's body is not known there). An instance already
/// checked, as an imported one is, that touches no buffer ends nothing.
#[test]
fn a_literal_runs_the_from_list_it_desugars_to() {
    expect_refused("from-list-running-a-writer", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_literal_runs_the_from_list_it_desugars_to"), &[("_n_BUFFER_PROOF", &(buffer_proof_src()).to_string()), ("_n_BUFFER_WRITE", &(BUFFER_WRITE).to_string())]), &["stale evidence", "`$byte-content`"]);
    expect_checks("imported-from-list-touching-no-buffer", common::cinch_corpus::source("refinement_call_arguments", "a_literal_runs_the_from_list_it_desugars_to_2"));
}

/// A `do` block through a provider binder calls the provider's `bind`
/// before the rest of the block, and the caller chooses the instance, so
/// each statement is a write there. A plain `do` is a sequence of lets.
#[test]
fn a_provider_bind_runs_before_the_rest_of_the_block() {
    expect_refused("provider-bind", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_provider_bind_runs_before_the_rest_of_the_block"), &[("_n_BUFFER_PROOF", &(buffer_proof_src()).to_string())]), &["stale evidence", "`$byte-content`"]);
    expect_checks("plain-do", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_provider_bind_runs_before_the_rest_of_the_block_2"), &[("_n_BUFFER_PROOF", &(buffer_proof_src()).to_string())]));
}

/// Passing evidence is a use of it, however the argument is spelled: a
/// relay's result that holds a proof older than the relay's write, or a
/// field of a record made before a write, is stale when it is passed on,
/// as it is when bound first.
#[test]
fn stale_evidence_passed_as_an_argument_is_refused() {
    for (name, passed) in [
        ("relayed-result", "use-dec b (relay b w)"),
        ("record-field", "(let r: Held (rd0 b <= 3); r = Held { n = 0, d = Yes w } in
    let u = {write} in
    use-dec b r.d)"),
    ] {
        let source = |write: &str| common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "stale_evidence_passed_as_an_argument_is_refused"), &[("_n_BUFFER_PROOF", &(buffer_proof_src()).to_string()), ("_n_HELD", &(held_src()).to_string()), ("_n_write", &(write).to_string()), ("_p0", &(passed.replace("{write}", write)).to_string())]);
        expect_refused(&format!("{name}-passed-across-write"), &source(BUFFER_WRITE),
            &["stale evidence", "`$byte-content`"]);
        expect_checks(&format!("{name}-passed-without-write"), &source("()"));
    }
}

/// A caller takes a function's result as made at the call, so a body that
/// returns evidence older than one of its writes is refused: directly,
/// through a call that hands it back, or through a field.
#[test]
fn stale_evidence_returned_to_the_caller_is_refused() {
    for (name, returned) in [("direct", "d"), ("through-a-call", "ident d"), ("through-a-field", "r.d")] {
        let source = |write: &str| common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "stale_evidence_returned_to_the_caller_is_refused"), &[("_n_BUFFER_PROOF", &(buffer_proof_src()).to_string()), ("_n_HELD", &(held_src()).to_string()), ("_n_write", &(write).to_string()), ("_n_returned", &(returned).to_string())]);
        expect_refused(&format!("{name}-returned-across-write"), &source(BUFFER_WRITE),
            &["stale evidence", "`$byte-content`"]);
        expect_checks(&format!("{name}-returned-without-write"), &source("()"));
    }
}

/// A deferred value hands over what it holds when it is forced. A relay
/// returning a `Later (Dec p)` built from the proof it was given is no
/// fresher than that proof (the relay's closure keeps its call a write
/// even without one), and a thunk kept across a write yields a stale
/// decision; without the write the kept thunk yields a usable one.
#[test]
fn a_decision_inside_a_deferred_value_is_as_old_as_its_proof() {
    expect_refused("later-relayed-across-write", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_decision_inside_a_deferred_value_is_as_old_as_its_proof"), &[("_n_BUFFER_PROOF", &(buffer_proof_src()).to_string()), ("_n_BUFFER_WRITE", &(BUFFER_WRITE).to_string())]), &["stale evidence", "`$byte-content`"]);
    let kept = |write: &str| common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_decision_inside_a_deferred_value_is_as_old_as_its_proof_2"), &[("_n_BUFFER_PROOF", &(buffer_proof_src()).to_string()), ("_n_write", &(write).to_string())]);
    expect_refused("later-kept-across-write", &kept(BUFFER_WRITE), &["stale evidence", "`$byte-content`"]);
    expect_checks("later-kept-without-write", &kept("()"));
}

/// A `let` that destructures a value binds components as old as the
/// value, as a `case` does: a pair or record a relay returned, or a local
/// pair opened after a write, yields a stale decision.
#[test]
fn a_destructuring_let_keeps_the_age_of_the_value() {
    for (name, opened) in [
        ("relayed-pair", "let (n, d) = relay-pair b w in"),
        ("relayed-record", "let Held { n = n, d = d } = relay-held b w in"),
        ("kept-pair", "let t: (Nat, Dec (rd0 b <= 3)); t = (0, Yes w) in
    let v = {write} in
    let (n, d) = t in"),
    ] {
        let source = |write: &str| common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_destructuring_let_keeps_the_age_of_the_value"), &[("_n_BUFFER_PROOF", &(buffer_proof_src()).to_string()), ("_n_HELD", &(held_src()).to_string()), ("_n_write", &(write).to_string()), ("_p0", &(opened.replace("{write}", write)).to_string())]);
        expect_refused(&format!("{name}-destructured-across-write"), &source(BUFFER_WRITE),
            &["stale evidence", "`$byte-content`"]);
        expect_checks(&format!("{name}-destructured-without-write"), &source("()"));
    }
}

/// A type indexed by a buffer reading can carry evidence about it even
/// when none of its declared fields mentions a buffer: `Pkg (rd0 b)`
/// holds a proof of `rd0 b <= 3`. Relayed through a writing call or kept
/// across a write, it yields a stale proof.
#[test]
fn an_index_that_reads_a_buffer_makes_a_carrier() {
    for (name, opened) in [
        ("relayed", "case relay-pkg b w of
      MkPkg w2 -> need-rd-proof b w2"),
        ("kept", "let k: Pkg (rd0 b); k = MkPkg w in
    let v = {write} in
    case k of
      MkPkg w2 -> need-rd-proof b w2"),
    ] {
        let source = |write: &str| common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "an_index_that_reads_a_buffer_makes_a_carrier"), &[("_n_BUFFER_PROOF", &(buffer_proof_src()).to_string()), ("_n_write", &(write).to_string()), ("_p0", &(opened.replace("{write}", write)).to_string())]);
        expect_refused(&format!("{name}-package-across-write"), &source(BUFFER_WRITE),
            &["stale evidence", "`$byte-content`"]);
        expect_checks(&format!("{name}-package-without-write"), &source("()"));
    }
}

/// `probe b` and its helpers over the buffer reader and the record that
/// can hold a decision, with `{write}` in `body` replaced.
fn probe_source(body: &str, write: &str) -> String {
    common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "probe_source"), &[("_n_BUFFER_PROOF", &(buffer_proof_src()).to_string()), ("_n_HELD", &(held_src()).to_string()), ("_p0", &(body.replace("{write}", write)).to_string())])
}

fn expect_stale_only_across_the_write(name: &str, body: &str) {
    expect_refused(&format!("{name}-across-write"), &probe_source(body, BUFFER_WRITE),
        &["stale evidence", "`$byte-content`"]);
    expect_checks(&format!("{name}-without-write"), &probe_source(body, "()"));
}

/// A handler answers an operation only when its whole label is the
/// operation's, type argument included: a `Put Nat` operation inside an
/// inner `Put Bool` handler that writes nothing goes to the outer `Put Nat`
/// handler, whose write ends the decision. An operation the inner handler
/// does answer keeps it, whatever the outer one writes.
#[test]
fn a_perform_is_cleared_only_by_the_handler_of_its_whole_label() {
    let body = |performed: &str| common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_perform_is_cleared_only_by_the_handler_of_its_whole_label"), &[("_n_performed", &(performed).to_string())]);
    expect_stale_only_across_the_write("outer-label-answers", &body("put (bytes-len b)"));
    expect_checks("inner-label-answers", &probe_source(&body("put True"), BUFFER_WRITE));
}

/// A closure is as old as the evidence it captures, whatever its type
/// says: a decision it returns or a proof its body uses, `case`-bound or
/// a parameter. Called after a write or returned past one, it is stale.
/// A callee that writes before running a closure it was given makes what
/// the closure captured stale too; a closure that captured nothing is
/// unaffected.
#[test]
fn a_closure_is_as_old_as_the_evidence_it_captures() {
    expect_stale_only_across_the_write("returning-a-decision", common::cinch_corpus::source("refinement_call_arguments", "a_closure_is_as_old_as_the_evidence_it_captures"));
    expect_stale_only_across_the_write("using-a-case-bound-proof", common::cinch_corpus::source("refinement_call_arguments", "a_closure_is_as_old_as_the_evidence_it_captures_2"));
    expect_stale_only_across_the_write("returned-past-a-write", common::cinch_corpus::source("refinement_call_arguments", "a_closure_is_as_old_as_the_evidence_it_captures_3"));
    let handed = |closure: &str| probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_closure_is_as_old_as_the_evidence_it_captures_4"), &[("_n_BUFFER_WRITE", &(BUFFER_WRITE).to_string()), ("_n_closure", &(closure).to_string())]), "");
    expect_refused("run-by-a-writing-callee", &handed("\\v -> need-rd-proof b w"), &["stale evidence", "`$byte-content`"]);
    expect_checks("capturing-nothing-run-by-a-writing-callee", &handed("\\v -> 0"));
}

/// An argument at a rank-n type is a closure like any other: one returning
/// a field of a record made before a write hands over a stale decision.
#[test]
fn a_polymorphic_argument_is_as_old_as_what_it_captures() {
    let source = |closure: &str| probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_polymorphic_argument_is_as_old_as_what_it_captures"), &[("_n_closure", &(closure).to_string())]), BUFFER_WRITE);
    expect_refused("rank-n-captured-field", &source("\\x -> r.d"), &["stale evidence", "`$byte-content`"]);
    expect_checks("rank-n-fresh-decision", &source("\\x -> decide (rd0 b <= 3)"));
}

/// A constructor field is handed into the value: a fresh proof field
/// beside it does not make a stale decision field fresh. Deciding that
/// fresh proof reads the buffer, which already ends older facts, so the
/// shape without a write proves it from the one decision instead.
#[test]
fn a_fresh_field_does_not_hide_a_stale_one() {
    let two = common::cinch_corpus::source("refinement_call_arguments", "a_fresh_field_does_not_hide_a_stale_one");
    expect_checks("constructor-fields-without-write", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_fresh_field_does_not_hide_a_stale_one_2"), &[("_n_two", &(two).to_string())]), ""));
    expect_refused("constructor-shadow-across-write", &probe_source(common::cinch_corpus::source("refinement_call_arguments", "a_fresh_field_does_not_hide_a_stale_one_3"), BUFFER_WRITE), &["stale evidence", "`$byte-content`"]);
}

/// A memo cell hands over what its body holds when it is forced, however
/// late: a decision or a field of a record made before a write.
#[test]
fn a_memo_cell_is_as_old_as_its_body() {
    expect_stale_only_across_the_write("memo-of-a-decision", common::cinch_corpus::source("refinement_call_arguments", "a_memo_cell_is_as_old_as_its_body"));
    expect_stale_only_across_the_write("memo-of-a-field", common::cinch_corpus::source("refinement_call_arguments", "a_memo_cell_is_as_old_as_its_body_2"));
}

/// A list literal's elements are handed into the list: a decision, or a
/// field of a record, made before a write is stale there.
#[test]
fn a_list_element_is_as_old_as_its_evidence() {
    expect_stale_only_across_the_write("listed-decision", common::cinch_corpus::source("refinement_call_arguments", "a_list_element_is_as_old_as_its_evidence"));
    expect_stale_only_across_the_write("listed-field", common::cinch_corpus::source("refinement_call_arguments", "a_list_element_is_as_old_as_its_evidence_2"));
}

/// A meta lint that reads the checked Core, and a `#[materialize]` rule,
/// wrap terms in source positions; neither changes which evidence is
/// stale.
#[test]
fn a_meta_lint_changes_no_staleness_verdict() {
    expect_stale_only_across_the_write("materialized-relay", common::cinch_corpus::source("refinement_call_arguments", "a_meta_lint_changes_no_staleness_verdict"));
    expect_stale_only_across_the_write("dominance-lint-identity", common::cinch_corpus::source("refinement_call_arguments", "a_meta_lint_changes_no_staleness_verdict_2"));
    expect_stale_only_across_the_write("materialized-curried-call", common::cinch_corpus::source("refinement_call_arguments", "a_meta_lint_changes_no_staleness_verdict_3"));
}

/// A rigid label argument never unifies with a concrete one, yet the
/// handler may still answer once the outer binder is instantiated, so the
/// pair is a may-match. Reading it as "cannot match" would let an outer
/// clean handler clear an operation the inner writing handler may answer;
/// the whole-label rule conservatively refuses it either way.
#[test]
fn a_rigid_label_argument_may_match_a_concrete_one() {
    expect_refused("rigid-inner-writes", &probe_source(common::cinch_corpus::source("refinement_call_arguments", "a_rigid_label_argument_may_match_a_concrete_one"), BUFFER_WRITE), &["stale evidence", "`$byte-content`"]);
    expect_refused("rigid-inner-clean", &probe_source(common::cinch_corpus::source("refinement_call_arguments", "a_rigid_label_argument_may_match_a_concrete_one_2"), BUFFER_WRITE), &["stale evidence", "`$byte-content`"]);
}

/// A refinement whose predicate observes buffer content is evidence about
/// the buffer, so holding the refined value across a write makes that
/// evidence stale, whether it is held in a `let` or passed as an argument.
/// Without the write it discharges the obligation. (A refined value stored
/// in a `#[repr(value)]` record field is not covered: constructing such a
/// record emits a value-record application the byte scan still treats as
/// a write.)
#[test]
fn a_refinement_that_observes_a_buffer_does_not_survive_a_write() {
    let head = common::cinch_corpus::source("refinement_call_arguments", "a_refinement_that_observes_a_buffer_does_not_survive_a_write");
    let held = common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_refinement_that_observes_a_buffer_does_not_survive_a_write_2"), &[("_n_head", &(head).to_string())]);
    expect_stale_only_across_the_write("refined-held", &held);
    let passed = common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_refinement_that_observes_a_buffer_does_not_survive_a_write_3"), &[("_n_head", &(head).to_string())]);
    expect_stale_only_across_the_write("refined-passed", &passed);
}

/// A decision made after a write is fresh: a dead `let d0 = decide ...`
/// whose `d0` the value never mentions is not part of the value, so it
/// does not age a later decision returned from the same body, nor one
/// passed as an argument.
#[test]
fn a_dead_decision_does_not_age_a_fresh_one() {
    expect_checks("fresh-result-after-a-write", &probe_source(
        common::cinch_corpus::source("refinement_call_arguments", "a_dead_decision_does_not_age_a_fresh_one"), BUFFER_WRITE));
    expect_checks("fresh-argument-after-a-write", &probe_source(
        common::cinch_corpus::source("refinement_call_arguments", "a_dead_decision_does_not_age_a_fresh_one_2"),
        BUFFER_WRITE));
}

/// A later argument that writes is read by the callee after the earlier
/// argument's evidence was made, so the earlier proof or decision is stale
/// where the call runs. Each shape names a proof, a decision, a refined
/// value, or a decision kept in a tuple, with the write in the last
/// argument. Without the write the call checks.
#[test]
fn a_later_argument_that_writes_uses_the_earlier_arguments_evidence() {
    let use2 = common::cinch_corpus::source("refinement_call_arguments", "a_later_argument_that_writes_uses_the_earlier_arguments_evidence");
    expect_stale_only_across_the_write("decision-then-write-arg", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_later_argument_that_writes_uses_the_earlier_arguments_evidence_2"), &[("_n_use2", &(use2).to_string())]));
    let use_p = common::cinch_corpus::source("refinement_call_arguments", "a_later_argument_that_writes_uses_the_earlier_arguments_evidence_3");
    expect_stale_only_across_the_write("proof-then-write-arg", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_later_argument_that_writes_uses_the_earlier_arguments_evidence_4"), &[("_n_use_p", &(use_p).to_string())]));
    // The same relay through a tuple: a later write in a tuple's second
    // component leaves the decision in its first component stale.
    expect_stale_only_across_the_write("tuple-second-write", common::cinch_corpus::source("refinement_call_arguments", "a_later_argument_that_writes_uses_the_earlier_arguments_evidence_5"));
}

/// A call returning a decision makes it at the call, not only the `decide`
/// builtin: a write after the call leaves the result stale. A call that
/// writes nothing after the decision leaves it fresh, as a decision made
/// after the write is.
#[test]
fn a_returned_decision_is_made_at_the_call() {
    let head = common::cinch_corpus::source("refinement_call_arguments", "a_returned_decision_is_made_at_the_call");
    expect_refused("returned-decision-across-write", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_returned_decision_is_made_at_the_call_2"), &[("_n_head", &(head).to_string())]), BUFFER_WRITE), &["stale evidence", "`$byte-content`"]);
    expect_checks("returned-decision-no-write", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_returned_decision_is_made_at_the_call_3"), &[("_n_head", &(head).to_string())]), BUFFER_WRITE));
}

/// A constructor is dated at its first field: a proof field beside a later
/// field that writes leaves the value stale, so the proof it opens no
/// longer proves the buffer. Without the write it does.
#[test]
fn a_constructor_is_dated_at_its_first_field() {
    expect_stale_only_across_the_write("ctor-proof-before-write-field", common::cinch_corpus::source("refinement_call_arguments", "a_constructor_is_dated_at_its_first_field"));
}

/// A refined value passed as an argument is evidence about the buffer made
/// where the argument is evaluated, so a later argument that writes leaves
/// it stale. Without the write the callee's obligation is discharged by the
/// refinement.
#[test]
fn a_refined_argument_is_used_where_it_is_passed() {
    let head = common::cinch_corpus::source("refinement_call_arguments", "a_refined_argument_is_used_where_it_is_passed");
    expect_stale_only_across_the_write("refined-arg-then-write", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_refined_argument_is_used_where_it_is_passed_2"), &[("_n_head", &(head).to_string())]));
}

/// A decision about a `Mut` region cell is invalidated by a write to that
/// cell: a `refSet` after the decision makes the pre-write evidence stale.
/// Without the write the obligation is discharged.
#[test]
fn a_mut_region_decision_does_not_survive_a_write() {
    let source = |write: &str| common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_mut_region_decision_does_not_survive_a_write"), &[("_n_write", &(write).to_string())]);
    expect_refused("mut-decision-across-write", &source("refSet m 9"), &["stale evidence"]);
    expect_checks("mut-decision-no-write", &source("()"));
}

/// A type-variable parameter applied to a callback after the callee's own
/// write is used after that write: the decision passed at the parameter is
/// stale. The obligation is derived at the definition (the callee writes
/// and then applies the parameter) and checked at the call, including when
/// the argument is forwarded through another definition. A callee that does
/// not write leaves the same call fresh.
#[test]
fn a_type_variable_argument_used_after_the_callees_write_is_stale() {
    let head = common::cinch_corpus::source("refinement_call_arguments", "a_type_variable_argument_used_after_the_callees_write_is_stale");
    let probe = common::cinch_corpus::source("refinement_call_arguments", "a_type_variable_argument_used_after_the_callees_write_is_stale_2");
    let writing = "(let u = (if 0 < bytes-len b then bytes-set b 0 200 else ()) in f x)";
    let clean = "f x";
    // Direct: the callee writes then applies the argument.
    let direct = format!("{head}\n{probe}").replace("{body}", writing).replace("{call}", "pass2 b (Yes w) (use-dec b)");
    expect_refused("typevar-arg-after-write", &probe_source(&direct, ""), &["stale evidence", "`$byte-content`"]);
    let direct_clean = format!("{head}\n{probe}").replace("{body}", clean).replace("{call}", "pass2 b (Yes w) (use-dec b)");
    expect_checks("typevar-arg-no-write", &probe_source(&direct_clean, ""));
    // Forwarding: `forward` passes the argument to the writing `pass2`.
    let fwd = common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_type_variable_argument_used_after_the_callees_write_is_stale_3"), &[("_n_head", &(head).to_string()), ("_n_probe", &(probe).to_string())])
        .replace("{body}", writing).replace("{call}", "forward b (Yes w) (use-dec b)");
    expect_refused("typevar-arg-forwarded", &probe_source(&fwd, ""), &["stale evidence", "`$byte-content`"]);
    // A formal the callee drops is not used after the write, so the same
    // call stays fresh even though the callee writes.
    let dropped = format!("{head}\n{probe}").replace("{body}", "(let u = (if 0 < bytes-len b then bytes-set b 0 200 else ()) in 0)")
        .replace("{call}", "pass2 b (Yes w) (use-dec b)");
    expect_checks("typevar-arg-dropped", &probe_source(&dropped, ""));
    // A forwarding definition whose callee writes but drops the forwarded
    // formal leaves the call fresh too.
    let fwd_dropped = common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_type_variable_argument_used_after_the_callees_write_is_stale_4"), &[("_n_head", &(head).to_string()), ("_n_probe", &(probe).to_string())])
        .replace("{body}", "(let u = (if 0 < bytes-len b then bytes-set b 0 200 else ()) in 0)")
        .replace("{call}", "forward b (Yes w) (use-dec b)");
    expect_checks("typevar-arg-forwarded-dropped", &probe_source(&fwd_dropped, ""));
}

/// A closure that captures a decision about a `Mut` region is as old as
/// that region evidence: applying it after a `refSet` is stale, even
/// though the closure's own body writes nothing.
#[test]
fn a_closure_capturing_a_region_decision_does_not_survive_a_write() {
    let source = |write: &str| common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "a_closure_capturing_a_region_decision_does_not_survive_a_write"), &[("_n_write", &(write).to_string())]);
    expect_refused("closure-captured-region-across-write", &source("refSet m 9"), &["stale evidence"]);
    expect_checks("closure-captured-region-no-write", &source("()"));
}

/// R1 / `a1`/`a5`/`a5p`/`a6`/`l4`/`x6`: every call, handle, and lambda whose
/// result may carry evidence (in a record, tuple, or closure) attaches an
/// evaluation origin and respects post-resume / later-argument / inner writes.
#[test]
fn returned_containers_and_closures_keep_their_call_or_lambda_age() {
    let prelude = common::cinch_corpus::source("refinement_call_arguments", "returned_containers_and_closures_keep_their_call_or_lambda_age");
    expect_refused("a1-held-proj-later-arg", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "returned_containers_and_closures_keep_their_call_or_lambda_age_2"), &[("_n_prelude", &(prelude).to_string())]), BUFFER_WRITE), &["stale evidence", "`$byte-content`"]);
    expect_checks("a1n-held-proj-nowrite", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "returned_containers_and_closures_keep_their_call_or_lambda_age_3"), &[("_n_prelude", &(prelude).to_string())]), BUFFER_WRITE));

    expect_refused("a6-held-tuple-later-write", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "returned_containers_and_closures_keep_their_call_or_lambda_age_4"), &[("_n_prelude", &(prelude).to_string())]), BUFFER_WRITE), &["stale evidence", "`$byte-content`"]);

    let eff = common::cinch_corpus::source("refinement_call_arguments", "returned_containers_and_closures_keep_their_call_or_lambda_age_5");
    expect_refused("a5-held-handle-post-resume", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "returned_containers_and_closures_keep_their_call_or_lambda_age_6"), &[("_n_prelude", &(prelude).to_string()), ("_n_eff", &(eff).to_string())]), BUFFER_WRITE), &["stale evidence", "`$byte-content`"]);

    expect_refused("a5p-pair-handle-post-resume", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "returned_containers_and_closures_keep_their_call_or_lambda_age_7"), &[("_n_prelude", &(prelude).to_string()), ("_n_eff", &(eff).to_string())]), BUFFER_WRITE), &["stale evidence", "`$byte-content`"]);

    expect_refused("x6-handle-closure-post-resume", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "returned_containers_and_closures_keep_their_call_or_lambda_age_8"), &[("_n_prelude", &(prelude).to_string()), ("_n_eff", &(eff).to_string())]), BUFFER_WRITE), &["stale evidence", "`$byte-content`"]);

    expect_refused("l4-lambda-returns-stale-proj", &probe_source(common::cinch_corpus::source("refinement_call_arguments", "returned_containers_and_closures_keep_their_call_or_lambda_age_9"), BUFFER_WRITE), &["stale evidence", "`$byte-content`"]);
    expect_checks("l4n-lambda-returns-fresh-proj", &probe_source(common::cinch_corpus::source("refinement_call_arguments", "returned_containers_and_closures_keep_their_call_or_lambda_age_10"), BUFFER_WRITE));
}

/// False-refusal controls: `k1`/`k2` (fresh decision after a write), `k3`
/// (independent sibling fields in a tuple), `v3n` (comparing a refined value
/// without writes), and `a9` (closure parameter returning fresh `Dec`).
#[test]
fn fresh_decisions_independent_fields_and_clean_comparisons_are_accepted() {
    expect_checks("k1-fresh-decide-after-write", &probe_source(common::cinch_corpus::source("refinement_call_arguments", "fresh_decisions_independent_fields_and_clean_comparisons_are_accepted"), BUFFER_WRITE));

    expect_checks("k3-independent-tuple-fields", &probe_source(common::cinch_corpus::source("refinement_call_arguments", "fresh_decisions_independent_fields_and_clean_comparisons_are_accepted_2"), BUFFER_WRITE));

    expect_refused("k3-stale-first-tuple-field", &probe_source(common::cinch_corpus::source("refinement_call_arguments", "fresh_decisions_independent_fields_and_clean_comparisons_are_accepted_3"), BUFFER_WRITE), &["stale evidence", "`$byte-content`"]);

    expect_checks("v3n-refined-comparison-no-write", &probe_source(common::cinch_corpus::source("refinement_call_arguments", "fresh_decisions_independent_fields_and_clean_comparisons_are_accepted_4"), BUFFER_WRITE));

    expect_checks("a9-closure-param-fresh-decision", &probe_source(common::cinch_corpus::source("refinement_call_arguments", "fresh_decisions_independent_fields_and_clean_comparisons_are_accepted_5"), BUFFER_WRITE));
}

/// N2 / R2: refinements observing buffer content inside `Option`, `List`, and
/// user ADT/record fields still carry buffer evidence across a write.
#[test]
fn buffer_observing_refinements_in_data_fields_go_stale_across_writes() {
    let head = common::cinch_corpus::source("refinement_call_arguments", "buffer_observing_refinements_in_data_fields_go_stale_across_writes");
    expect_stale_only_across_the_write("option-refined-field", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "buffer_observing_refinements_in_data_fields_go_stale_across_writes_2"), &[("_n_head", &(head).to_string())]));

    expect_stale_only_across_the_write("adt-refined-field", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "buffer_observing_refinements_in_data_fields_go_stale_across_writes_3"), &[("_n_head", &(head).to_string())]));

    expect_stale_only_across_the_write("list-refined-element", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "buffer_observing_refinements_in_data_fields_go_stale_across_writes_4"), &[("_n_head", &(head).to_string())]));
}

/// `Mut` controls & soundness: `Mut` regions track disjointness (`m1` vs `m2`),
/// deferred handlers / memos / thunks (`mh1`–`mh4`), memo re-demands (`mm1`/`mm2`),
/// and `relay` / later-argument writes (`m3`, `m4`).
#[test]
fn mut_region_controls_and_deferred_writes() {
    let mut_head = common::cinch_corpus::source("refinement_call_arguments", "mut_region_controls_and_deferred_writes");
    // Disjoint Mut region control: write to m2 does not invalidate m1 decision.
    expect_checks("mut-disjoint-region-control", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "mut_region_controls_and_deferred_writes_2"), &[("_n_mut_head", &(mut_head).to_string())]));
    // Same region refused (`m1` + `m3` relay + `mh1`..`mh4` deferred writes).
    expect_refused("mut-relay-write", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "mut_region_controls_and_deferred_writes_3"), &[("_n_mut_head", &(mut_head).to_string())]), &["stale evidence"]);

    expect_refused("mut-later-arg-write", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "mut_region_controls_and_deferred_writes_4"), &[("_n_mut_head", &(mut_head).to_string())]), &["stale evidence"]);

    let eff = common::cinch_corpus::source("refinement_call_arguments", "mut_region_controls_and_deferred_writes_5");
    expect_refused("mut-handle-post-resume", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "mut_region_controls_and_deferred_writes_6"), &[("_n_mut_head", &(mut_head).to_string()), ("_n_eff", &(eff).to_string())]), &["stale evidence"]);

    expect_checks("mut-handle-clean-control", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "mut_region_controls_and_deferred_writes_7"), &[("_n_mut_head", &(mut_head).to_string()), ("_n_eff", &(eff).to_string())]));

    expect_refused("mut-memo-demand-write", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "mut_region_controls_and_deferred_writes_8"), &[("_n_mut_head", &(mut_head).to_string())]), &["stale evidence"]);

    expect_refused("memo-second-demand-after-write", &probe_source(common::cinch_corpus::source("refinement_call_arguments", "mut_region_controls_and_deferred_writes_9"), BUFFER_WRITE), &["stale evidence", "`$byte-content`"]);
    expect_checks("memo-first-demand-after-write", &probe_source(common::cinch_corpus::source("refinement_call_arguments", "mut_region_controls_and_deferred_writes_10"), BUFFER_WRITE));
}

/// Partial applications, local/projected heads, constrained & erased parameter
/// offsets, aliased/destructured formals, indirect writes, repeated forwarding,
/// shadowed proof uses, and unknown writing callees.
#[test]
fn partial_apps_offsets_aliasing_indirect_writes_and_unknown_callees() {
    let head = common::cinch_corpus::source("refinement_call_arguments", "partial_apps_offsets_aliasing_indirect_writes_and_unknown_callees");
    // Partial applications: inline, local binding, and record field.
    expect_refused("partial-app-inline", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "partial_apps_offsets_aliasing_indirect_writes_and_unknown_callees_2"), &[("_n_head", &(head).to_string())]), ""), &["stale evidence", "`$byte-content`"]);

    expect_refused("partial-app-local", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "partial_apps_offsets_aliasing_indirect_writes_and_unknown_callees_3"), &[("_n_head", &(head).to_string())]), ""), &["stale evidence", "`$byte-content`"]);

    expect_refused("partial-app-record-field", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "partial_apps_offsets_aliasing_indirect_writes_and_unknown_callees_4"), &[("_n_head", &(head).to_string())]), ""), &["stale evidence", "`$byte-content`"]);

    expect_checks("partial-app-clean-control", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "partial_apps_offsets_aliasing_indirect_writes_and_unknown_callees_5"), &[("_n_head", &(head).to_string())]), ""));

    // Dictionary + erased parameter offsets before the forwarded formal.
    expect_refused("dict-and-erased-param-offsets", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "partial_apps_offsets_aliasing_indirect_writes_and_unknown_callees_6"), &[("_n_head", &(head).to_string())]), ""), &["stale evidence", "`$byte-content`"]);
    expect_checks("dict-and-erased-param-clean", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "partial_apps_offsets_aliasing_indirect_writes_and_unknown_callees_7"), &[("_n_head", &(head).to_string())]), ""));

    // Aliased/destructured formal + repeated forwarding + indirect write.
    expect_refused("aliased-formal-indirect-repeated-forward", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "partial_apps_offsets_aliasing_indirect_writes_and_unknown_callees_8"), &[("_n_head", &(head).to_string())]), ""), &["stale evidence", "`$byte-content`"]);

    // Shadowed proof binding: stale outer `w` cannot hide behind fresh inner `w`,
    // and fresh inner `w` is not rejected when the outer `w` is stale.
    expect_checks("shadowed-proof-fresh-inner", &probe_source(common::cinch_corpus::source("refinement_call_arguments", "partial_apps_offsets_aliasing_indirect_writes_and_unknown_callees_9"), BUFFER_WRITE));

    // Unknown writing callee passed a writing helper, returned-lambda helper,
    // forwarded helper, and a clean helper.
    expect_refused("unknown-writing-callee", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "partial_apps_offsets_aliasing_indirect_writes_and_unknown_callees_10"), &[("_n_head", &(head).to_string())]), ""), &["stale evidence", "`$byte-content`"]);

    expect_refused("unknown-writing-callee-returned-lambda", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "partial_apps_offsets_aliasing_indirect_writes_and_unknown_callees_11"), &[("_n_head", &(head).to_string())]), ""), &["stale evidence", "`$byte-content`"]);

    expect_refused("unknown-writing-callee-forwarded", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "partial_apps_offsets_aliasing_indirect_writes_and_unknown_callees_12"), &[("_n_head", &(head).to_string())]), ""), &["stale evidence", "`$byte-content`"]);

    expect_checks("unknown-writing-callee-clean", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "partial_apps_offsets_aliasing_indirect_writes_and_unknown_callees_13"), &[("_n_head", &(head).to_string())]), ""));
}

#[test]
fn higher_order_partial_lambda_perform_and_diverging_callees() {
    let head = common::cinch_corpus::source("refinement_call_arguments", "higher_order_partial_lambda_perform_and_diverging_callees");
    // Diverging callee without a post-write summary: must replay passed evidence.
    expect_refused("diverges-callee", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "higher_order_partial_lambda_perform_and_diverging_callees_2"), &[("_n_head", &(head).to_string())]), ""), &["stale evidence", "`$byte-content`"]);

    // Over-applied lambda-returning callee (and clean control).
    expect_refused("over-applied-lambda-callee", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "higher_order_partial_lambda_perform_and_diverging_callees_3"), &[("_n_head", &(head).to_string())]), ""), &["stale evidence", "`$byte-content`"]);

    expect_checks("over-applied-lambda-callee-clean", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "higher_order_partial_lambda_perform_and_diverging_callees_4"), &[("_n_head", &(head).to_string())]), ""));

    // Local closure wrapping formal before a write.
    expect_refused("local-closure-delay-write", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "higher_order_partial_lambda_perform_and_diverging_callees_5"), &[("_n_head", &(head).to_string())]), ""), &["stale evidence", "`$byte-content`"]);

    // Partial application of a clean higher-order wrapper to a writing closure.
    expect_refused("ho-partial-var-direct", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "higher_order_partial_lambda_perform_and_diverging_callees_6"), &[("_n_head", &(head).to_string())]), ""), &["stale evidence", "`$byte-content`"]);

    expect_refused("ho-partial-var-apply2", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "higher_order_partial_lambda_perform_and_diverging_callees_7"), &[("_n_head", &(head).to_string())]), ""), &["stale evidence", "`$byte-content`"]);

    expect_refused("ho-partial-field-apply2", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "higher_order_partial_lambda_perform_and_diverging_callees_8"), &[("_n_head", &(head).to_string())]), ""), &["stale evidence", "`$byte-content`"]);

    // Helper passing a fresh writing lambda to `apply2` (and clean lambda control).
    expect_refused("fwd-writer-lambda", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "higher_order_partial_lambda_perform_and_diverging_callees_9"), &[("_n_head", &(head).to_string())]), ""), &["stale evidence", "`$byte-content`"]);

    expect_checks("fwd-clean-lambda", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "higher_order_partial_lambda_perform_and_diverging_callees_10"), &[("_n_head", &(head).to_string())]), ""));

    // Effect perform inside a helper whose handler writes bytes.
    expect_refused("perform-write-callee", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "higher_order_partial_lambda_perform_and_diverging_callees_11"), &[("_n_head", &(head).to_string())]), ""), &["stale evidence", "`$byte-content`"]);

    // Shadowed outer proof: outer `Dec` captured before write stays stale even
    // when a fresh inner `w` of the same name is introduced after the write.
    expect_refused("shadowed-proof-stale-outer-alias", &probe_source(common::cinch_corpus::source("refinement_call_arguments", "higher_order_partial_lambda_perform_and_diverging_callees_12"), BUFFER_WRITE), &["stale evidence", "`$byte-content`"]);

    // N1 polymorphic handler inside concrete handler (`a -> Nat` vs `Int -> Nat`).
    expect_refused("n1-rigid-handler-fun", common::cinch_corpus::source("refinement_call_arguments", "higher_order_partial_lambda_perform_and_diverging_callees_13"), &["stale evidence", "`$byte-content`"]);
}

#[test]
fn mut_refinements_named_synonyms_records_and_deferred_r1() {
    let head = common::cinch_corpus::source("refinement_call_arguments", "mut_refinements_named_synonyms_records_and_deferred_r1");
    let mut_head = common::cinch_corpus::source("refinement_call_arguments", "mut_refinements_named_synonyms_records_and_deferred_r1_2");

    // Mut region evidence (direct, Option, tuple, P1 later arg) + disjoint control.
    expect_refused("mut-refinement-call-result", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "mut_refinements_named_synonyms_records_and_deferred_r1_3"), &[("_n_mut_head", &(mut_head).to_string())]), &["stale evidence"]);

    expect_refused("mut-refinement-option-result", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "mut_refinements_named_synonyms_records_and_deferred_r1_4"), &[("_n_mut_head", &(mut_head).to_string())]), &["stale evidence"]);

    expect_refused("mut-refinement-pair-result", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "mut_refinements_named_synonyms_records_and_deferred_r1_5"), &[("_n_mut_head", &(mut_head).to_string())]), &["stale evidence"]);

    expect_refused("mut-refinement-p1-later-write", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "mut_refinements_named_synonyms_records_and_deferred_r1_6"), &[("_n_mut_head", &(mut_head).to_string())]), &["stale evidence"]);

    expect_checks("mut-refinement-disjoint-clean", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "mut_refinements_named_synonyms_records_and_deferred_r1_7"), &[("_n_mut_head", &(mut_head).to_string())]));

    // Named refinement synonym in Option / Tuple.
    expect_refused("named-byte-ref-synonym-opt", &probe_source(common::cinch_corpus::source("refinement_call_arguments", "mut_refinements_named_synonyms_records_and_deferred_r1_8"), BUFFER_WRITE), &["stale evidence", "`$byte-content`"]);

    expect_refused("named-byte-ref-synonym-box", &probe_source(common::cinch_corpus::source("refinement_call_arguments", "mut_refinements_named_synonyms_records_and_deferred_r1_9"), BUFFER_WRITE), &["stale evidence", "`$byte-content`"]);

    // P2: record literal with erased Prop + later writing field, and Mut Prop ctor.
    expect_refused("p2-record-inline-write", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "mut_refinements_named_synonyms_records_and_deferred_r1_10"), &[("_n_head", &(head).to_string())]), ""), &["stale evidence", "`$byte-content`"]);

    expect_refused("p2-record-write-after", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "mut_refinements_named_synonyms_records_and_deferred_r1_11"), &[("_n_head", &(head).to_string())]), ""), &["stale evidence", "`$byte-content`"]);

    expect_refused("p2-mut-prop-ctor-write", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "mut_refinements_named_synonyms_records_and_deferred_r1_12"), &[("_n_mut_head", &(mut_head).to_string())]), &["stale evidence"]);

    // R1: handler return clause, memo cell, and codata observation returning evidence after write.
    expect_refused("r1-handler-return-clause-write", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "mut_refinements_named_synonyms_records_and_deferred_r1_13"), &[("_n_head", &(head).to_string())]), ""), &["stale evidence", "`$byte-content`"]);

    expect_refused("r1-memo-cell-body-write", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "mut_refinements_named_synonyms_records_and_deferred_r1_14"), &[("_n_head", &(head).to_string())]), ""), &["stale evidence", "`$byte-content`"]);

    expect_refused("r1-codata-obs-body-write", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "mut_refinements_named_synonyms_records_and_deferred_r1_15"), &[("_n_head", &(head).to_string())]), ""), &["stale evidence", "`$byte-content`"]);

    // Sibling closure argument forwarded via a lambda-bound parameter.
    expect_refused("fwd3-dirty-sibling-lambda", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "mut_refinements_named_synonyms_records_and_deferred_r1_16"), &[("_n_head", &(head).to_string())]), ""), &["stale evidence", "`$byte-content`"]);

    expect_checks("fwd3-clean-sibling-lambda", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "mut_refinements_named_synonyms_records_and_deferred_r1_17"), &[("_n_head", &(head).to_string())]), ""));

    // Recursive let-block (elab_letrec_form) memo cell body write and unannotated non-function value.
    expect_refused("r1-letrec-memo-cell-body-write", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "mut_refinements_named_synonyms_records_and_deferred_r1_18"), &[("_n_head", &(head).to_string())]), ""), &["stale evidence", "`$byte-content`"]);

    expect_refused("letrec-unannotated-dec-write", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "mut_refinements_named_synonyms_records_and_deferred_r1_19"), &[("_n_head", &(head).to_string())]), ""), &["stale evidence", "`$byte-content`"]);

    // N2/R2: Indexed ADT / existential Prop carrier returned from helper retains footprint.
    expect_refused("byte-indexed-pkg-call-write", &probe_source(&common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "mut_refinements_named_synonyms_records_and_deferred_r1_20"), &[("_n_head", &(head).to_string())]), ""), &["stale evidence", "`$byte-content`"]);

    expect_refused("mut-mbox-call-write", &common::cinch_corpus::fill(&common::cinch_corpus::source("refinement_call_arguments", "mut_refinements_named_synonyms_records_and_deferred_r1_21"), &[("_n_mut_head", &(mut_head).to_string())]), &["stale evidence"]);
}
