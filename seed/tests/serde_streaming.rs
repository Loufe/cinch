//! Slice 6: format-agnostic streaming `SerSink` / `DeSource` records.

mod common;

use std::process::Command;

fn run_program(tag: &str, source: &str) -> i32 {
    let dir = common::project(tag, &[("Main.cinch", source)]);
    let exe = common::build(&dir, "Main.cinch", "prog").expect("build streaming serde program");
    let out = Command::new(&exe)
        .env("CINCH_LEAK_CHECK", "1")
        .env("CINCH_RC_DEBUG", "1")
        .output()
        .expect("run streaming serde program");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("leaked=0"), "{tag}: {stderr}");
    out.status.code().expect("exit code")
}

#[test]
fn serialize_i64_streams_through_callback_record() {
    let source = r#"
import data/serde
import effect/throw (Throw, throw)

make-sink: forall (r: Region). Mut r I64 -> SerSink r Int
make-sink _m = SerSink {
  ser-unit = \_ -> pure (),
  ser-bool = \b -> pure (),
  ser-i64 = \x -> throw 99,
  ser-string = \s -> pure (),
  ser-list-begin = \n -> pure (),
  ser-list-end = \_ -> pure (),
  ser-record-begin = \n -> pure (),
  ser-field = \_ -> pure (),
  ser-record-end = \_ -> pure (),
  ser-error = \_ -> throw 90,
}

run: Int
run = withLocal (0: I64) (\m ->
  handle (do
    serialize-into (make-sink m) (7: I64)
    pure 0) with (handler Throw Int
    return x -> x
    throw e -> e))

main: Int
main = run
"#;
    assert_eq!(run_program("serde-serialize-i64", source), 99);
}

#[test]
fn deserialize_i64_streams_through_callback_record() {
    let source = r#"
import data/serde
import effect/throw (Throw, throw)

make-source: forall (r: Region). Mut r I64 -> DeSource r Int
make-source _m = DeSource {
  de-unit = \_ -> pure (),
  de-bool = \_ -> pure True,
  de-i64 = \_ -> pure (7: I64),
  de-string = \_ -> pure "",
  de-list-begin = \_ -> pure (0: I64),
  de-record-begin = \_ -> pure (0: I64),
  de-field = \_ -> pure False,
  de-list-end = \_ -> pure (),
  de-error = \_ -> throw 90,
  de-attachment = \_ -> throw 90,
  de-record-end = \_ -> pure (),
}

decode-i64: forall (r: Region). DeSource r Int -> [Mut r, Throw Int] I64
decode-i64 src = deserialize-from src

run: Int
run = withLocal (0: I64) (\m ->
  handle (do
    x <- decode-i64 (make-source m)
    pure (if x == (7: I64) then 1 else 0)) with (handler Throw Int
    return x -> x
    throw e -> 0))

main: Int
main = run
"#;
    assert_eq!(run_program("serde-deserialize-i64", source), 1);
}

#[test]
fn serialize_list_streams_length_and_elements() {
    let source = r#"
import data/serde
import data/list (List, Nil, Cons)
import effect/throw (Throw, throw)

make-sink: forall (r: Region). Mut r I64 -> SerSink r Int
make-sink _m = SerSink {
  ser-unit = \_ -> pure (),
  ser-bool = \b -> pure (),
  ser-i64 = \x -> if x == (2: I64) then throw 99 else pure (),
  ser-string = \s -> pure (),
  ser-list-begin = \n -> if n == (2: I64) then pure () else throw 98,
  ser-list-end = \_ -> pure (),
  ser-record-begin = \n -> pure (),
  ser-field = \_ -> pure (),
  ser-record-end = \_ -> pure (),
  ser-error = \_ -> throw 90,
}

run: Int
run = withLocal (0: I64) (\m ->
  handle (do
    serialize-into (make-sink m) (Cons (1: I64) (Cons (2: I64) Nil))
    pure 0) with (handler Throw Int
    return x -> x
    throw e -> e))

main: Int
main = run
"#;
    assert_eq!(run_program("serde-serialize-list", source), 99);
}

#[test]
fn serialize_option_streams_record_callbacks() {
    let source = r#"
import data/serde
import data/option (Option, Some, None)
import effect/throw (Throw, throw)

make-sink: forall (r: Region). Mut r I64 -> SerSink r Int
make-sink _m = SerSink {
  ser-unit = \_ -> pure (),
  ser-bool = \_ -> pure (),
  ser-i64 = \_ -> pure (),
  ser-string = \_ -> pure (),
  ser-list-begin = \_ -> pure (),
  ser-list-end = \_ -> pure (),
  ser-record-begin = \n -> if n == (1: I64) then pure () else throw 97,
  ser-field = \name -> if name == "value" then pure () else throw 96,
  ser-record-end = \_ -> pure (),
  ser-error = \_ -> throw 90,
}

run: Int
run = withLocal (0: I64) (\m ->
  handle (do
    serialize-into (make-sink m) (Some (3: I64))
    pure 0) with (handler Throw Int
    return x -> x
    throw e -> e))

main: Int
main = run
"#;
    assert_eq!(run_program("serde-serialize-option", source), 0);
}

#[test]
fn serialize_result_streams_record_callbacks() {
    let source = r#"
import data/serde
import data/result (Result, Ok, Err)
import effect/throw (Throw, throw)

make-sink: forall (r: Region). Mut r I64 -> SerSink r Int
make-sink _m = SerSink {
  ser-unit = \_ -> pure (),
  ser-bool = \_ -> pure (),
  ser-i64 = \_ -> pure (),
  ser-string = \_ -> pure (),
  ser-list-begin = \_ -> pure (),
  ser-list-end = \_ -> pure (),
  ser-record-begin = \n -> if n == (1: I64) then pure () else throw 95,
  ser-field = \name -> if name == "err" then pure () else throw 94,
  ser-record-end = \_ -> pure (),
  ser-error = \_ -> throw 90,
}

result-value: Result I64 Bool
result-value = Err (7: I64)

run: Int
run = withLocal (0: I64) (\m ->
  handle (do
    serialize-into (make-sink m) result-value
    pure 0) with (handler Throw Int
    return x -> x
    throw e -> e))

main: Int
main = run
"#;
    assert_eq!(run_program("serde-serialize-result", source), 0);
}

#[test]
fn deserialize_option_reads_record_callbacks() {
    let source = r#"
import data/serde
import data/option (Option, Some, None)
import effect/throw (Throw, throw)

make-source: forall (r: Region). Mut r I64 -> DeSource r Int
make-source _m = DeSource {
  de-unit = \_ -> pure (),
  de-bool = \_ -> pure True,
  de-i64 = \_ -> pure (7: I64),
  de-string = \_ -> pure "",
  de-list-begin = \_ -> pure (0: I64),
  de-record-begin = \_ -> pure (1: I64),
  de-field = \name -> pure (name == "value"),
  de-list-end = \_ -> pure (),
  de-error = \_ -> throw 90,
  de-attachment = \_ -> throw 90,
  de-record-end = \_ -> pure (),
}

decode-option: forall (r: Region). DeSource r Int -> [Mut r, Throw Int] (Option I64)
decode-option src = deserialize-from src

run: Int
run = withLocal (0: I64) (\m ->
  handle (do
    x <- decode-option (make-source m)
    pure (case x of Some n -> if n == (7: I64) then 1 else 0; None -> 0)) with (handler Throw Int
    return x -> x
    throw e -> 0))

main: Int
main = run
"#;
    assert_eq!(run_program("serde-deserialize-option", source), 1);
}

#[test]
fn deserialize_result_reads_record_callbacks() {
    let source = r#"
import data/serde
import data/result (Result, Ok, Err)
import effect/throw (Throw, throw)

make-source: forall (r: Region). Mut r I64 -> DeSource r Int
make-source _m = DeSource {
  de-unit = \_ -> pure (),
  de-bool = \_ -> pure True,
  de-i64 = \_ -> pure (7: I64),
  de-string = \_ -> pure "",
  de-list-begin = \_ -> pure (0: I64),
  de-record-begin = \_ -> pure (1: I64),
  de-field = \name -> pure (name == "ok"),
  de-list-end = \_ -> pure (),
  de-error = \_ -> throw 90,
  de-attachment = \_ -> throw 90,
  de-record-end = \_ -> pure (),
}

decode-result: forall (r: Region). DeSource r Int -> [Mut r, Throw Int] (Result I64 I64)
decode-result src = deserialize-from src

run: Int
run = withLocal (0: I64) (\m ->
  handle (do
    x <- decode-result (make-source m)
    pure (case x of Ok n -> if n == (7: I64) then 1 else 0; Err _ -> 0)) with (handler Throw Int
    return x -> x
    throw e -> 0))

main: Int
main = run
"#;
    assert_eq!(run_program("serde-deserialize-result", source), 1);
}

#[test]
fn deserialize_list_reads_elements() {
    let source = r#"
import data/serde
import data/list (List, Nil, Cons)
import effect/throw (Throw, throw)

make-source: forall (r: Region). Mut r I64 -> DeSource r Int
make-source _m = DeSource {
  de-unit = \_ -> pure (),
  de-bool = \_ -> pure True,
  de-i64 = \_ -> pure (7: I64),
  de-string = \_ -> pure "",
  de-list-begin = \_ -> pure (2: I64),
  de-record-begin = \_ -> pure (0: I64),
  de-field = \_ -> pure False,
  de-list-end = \_ -> pure (),
  de-error = \_ -> throw 90,
  de-attachment = \_ -> throw 90,
  de-record-end = \_ -> pure (),
}

decode-list: forall (r: Region). DeSource r Int -> [Mut r, Throw Int] (List I64)
decode-list src = deserialize-from src

run: Int
run = withLocal (0: I64) (\m ->
  handle (do
    x <- decode-list (make-source m)
    pure (case x of Cons a (Cons b _) -> if a == b then 1 else 0; _ -> 0)) with (handler Throw Int
    return x -> x
    throw e -> 0))

main: Int
main = run
"#;
    assert_eq!(run_program("serde-deserialize-list", source), 1);
}

#[test]
fn serialize_tuple_records_fields() {
    let source = r#"
import data/serde
import effect/throw (Throw, throw)

make-sink: forall (r: Region). Mut r I64 -> SerSink r Int
make-sink _m = SerSink {
  ser-unit = \_ -> pure (),
  ser-bool = \_ -> pure (),
  ser-i64 = \n -> if n == (7: I64) then pure () else if n == (8: I64) then pure () else throw 98,
  ser-string = \_ -> pure (),
  ser-list-begin = \_ -> pure (),
  ser-list-end = \_ -> pure (),
  ser-record-begin = \n -> if n == (1: I64) then pure () else throw 99,
  ser-field = \name -> pure (),
  ser-record-end = \_ -> pure (),
  ser-error = \_ -> throw 90,
}

run: Int
run = withLocal (0: I64) (\m ->
  handle (do
    serialize-into (make-sink m) ((7: I64), (8: I64))
    pure 0) with (handler Throw Int
    return x -> x
    throw e -> e))

main: Int
main = run
"#;
    assert_eq!(run_program("serde-serialize-tuple", source), 0);
}

#[test]
fn decode_mixed_pair_with_folded_trace_segment() {
    let source = r#"
import data/serde
import data/serde/binary
import data/result (Result, Ok, Err)
import effect/throw (TraceSegment, RepeatedFrames)

decode: Bytes -> Result String (Bool, TraceSegment)
decode bytes = decode-binary bytes

main: Int
main = case encode-binary (True, RepeatedFrames 6 6) of
  Ok bytes -> case decode bytes of
    Ok (True, RepeatedFrames 6 6) -> 7
    _ -> 0
  Err _ -> 1
"#;
    assert_eq!(run_program("serde-repeated-frames", source), 7);
}

#[test]
fn deserialize_caught_reconstructs_error_and_trace() {
    let source = r#"
import data/serde
import effect/throw (Throw, Caught, MkCaught, caught-error, throw)
import effect/throw (Trace, MkTrace, TraceSegment, MkTraceSegment, empty-trace)

make-source: forall (r: Region). Mut r I64 -> DeSource r Int
make-source _m = DeSource {
  de-unit = \_ -> pure (),
  de-bool = \_ -> pure True,
  de-i64 = \_ -> pure (7: I64),
  de-string = \_ -> pure "frame",
  de-list-begin = \_ -> pure (1: I64),
  de-record-begin = \_ -> pure (1: I64),
  de-field = \_ -> pure True,
  de-list-end = \_ -> pure (),
  de-error = \_ -> throw 90,
  de-attachment = \_ -> throw 90,
  de-record-end = \_ -> pure (),
}

decode-caught: forall (r: Region). DeSource r Int -> [Mut r, Throw Int] (Caught I64)
decode-caught src = deserialize-from src

run: Int
run = withLocal (0: I64) (\m ->
  handle (do
    caught <- decode-caught (make-source m)
    if caught-error caught == (7: I64) then pure 1 else pure 0) with (handler Throw Int
    return x -> x
    throw e -> 0))

main: Int
main = run
"#;
    assert_eq!(run_program("serde-deserialize-caught", source), 1);
}

#[test]
fn deserialize_error_report_reconstructs_fields() {
    let source = r#"
import data/serde
import effect/throw (Throw, throw, ErrorReport, MkErrorReport, error-report-message, error-report-payload)
import effect/throw (Trace, MkTraceSegment)

make-source: forall (r: Region). Mut r I64 -> DeSource r Int
make-source _m = DeSource {
  de-unit = \_ -> pure (),
  de-bool = \_ -> pure True,
  de-i64 = \_ -> pure (7: I64),
  de-string = \_ -> pure "report",
  de-list-begin = \_ -> pure (1: I64),
  de-record-begin = \_ -> pure (1: I64),
  de-field = \_ -> pure True,
  de-list-end = \_ -> pure (),
  de-error = \_ -> throw 90,
  de-attachment = \_ -> throw 90,
  de-record-end = \_ -> pure (),
}

decode-report: forall (r: Region). DeSource r Int -> [Mut r, Throw Int] (ErrorReport I64)
decode-report src = deserialize-from src

run: Int
run = withLocal (0: I64) (\m ->
  handle (do
    report <- decode-report (make-source m)
    if error-report-payload report == (7: I64) then pure 1 else pure 0) with (handler Throw Int
    return x -> x
    throw e -> 0))

main: Int
main = run
"#;
    assert_eq!(run_program("serde-deserialize-error-report", source), 1);
}

#[test]
fn binary_round_trip_reconstructs_both_result_arms_and_the_unwind_order() {
    let source = r#"
import data/serde
import data/serde/binary
import data/core (List, Nil, Cons, Option, Some, None, Result, Ok, Err)
import effect/throw

round-trip: Caught (Result String (Option I64)) -> Result String (Caught (Result String (Option I64)))
round-trip value = case encode-binary value of
  Err msg -> Err msg
  Ok bytes -> decode-binary bytes

main: Int
main =
  let trace = MkTrace [MkTraceSegment "work" 1 4, RepeatedFrames 2 17, CleanupReceipt "release" 8 3]
  in case round-trip (MkCaught (Ok (Some (42: I64))) trace) of
    Ok (MkCaught (Ok (Some 42)) (MkTrace sites)) -> case sites of
      Cons (MkTraceSegment name 1 4) (Cons (RepeatedFrames 2 17) (Cons (CleanupReceipt label 8 3) Nil)) ->
        if name == "work" && label == "release" then case round-trip (MkCaught (Err "café") empty-trace) of
          Ok (MkCaught (Err msg) (MkTrace Nil)) -> if msg == "café" then 7 else 1
          _ -> 2
        else 3
      _ -> 4
    _ -> 5
"#;
    assert_eq!(run_program("serde-binary-caught", source), 7);
}

#[test]
fn binary_rejects_malformed_frames_and_trailing_data() {
    let source = r#"
import data/serde
import data/serde/binary
import data/bytes (bytes-from-u8s)
import data/core (List, Result, Ok, Err)
import effect/throw (TraceSegment)

frames: List U8 -> Result String (List TraceSegment)
frames input = decode-binary (bytes-from-u8s input)

rejected: List U8 -> String -> Bool
rejected input reason = case frames input of
  Err msg -> msg == reason
  Ok _ -> False

main: Int
main =
  if not (rejected [5, 255, 255, 255, 255, 255, 255, 255, 255, 6] "negative list length") then 1
  else if not (rejected [5, 0, 0] "truncated integer") then 2
  else if not (rejected [5, 0, 0, 0, 0, 0, 0, 0, 0, 9] "unexpected binary token") then 3
  else if not (rejected [5, 0, 0, 0, 0, 0, 0, 0, 0, 6, 0] "trailing binary input") then 4
  else if not (rejected [5, 1, 0, 0, 0, 0, 0, 0, 0, 7, 42, 0, 0, 0, 0, 0, 0, 0] "unknown trace segment tag") then 5
  else 7
"#;
    assert_eq!(run_program("serde-binary-invalid", source), 7);
}

#[test]
fn json_streams_escaped_frames_and_nested_list_boundaries() {
    let source = r#"
import data/serde
import data/serde/json
import data/core (List, Nil, Cons, Result, Ok, Err, Option, Some, None)
import effect/throw

decode: Bytes -> Result String (Caught (List (Option I64)))
decode bytes = decode-json bytes

main: Int
main =
  let value = MkCaught [Some (-9223372036854775808: I64), None] (MkTrace [CleanupReceipt "a\"b\n" 8 7])
  in case encode-json value of
    Err _ -> 1
    Ok bytes -> case decode bytes of
      Ok (MkCaught (Cons (Some x) (Cons None Nil)) (MkTrace (Cons (CleanupReceipt label 8 7) Nil))) ->
        if label == "a\"b\n" && x == (-9223372036854775808: I64) then 7 else 2
      _ -> 3
"#;
    assert_eq!(run_program("serde-json-caught", source), 7);
}

#[test]
fn json_decodes_external_records_and_refuses_invalid_tags_fields_and_counts() {
    let source = r#"
import data/serde
import data/serde/json
import data/string (string-to-bytes)
import data/core (List, Nil, Cons, Result, Ok, Err)
import effect/throw

decode: String -> Result String (List TraceSegment)
decode s = decode-json (string-to-bytes s)

invalid: String -> Bool
invalid s = case decode s of
  Ok _ -> False
  Err _ -> True

main: Int
main = case decode " [1, {\"$tag\":2, \"period\":8, \"omitted\":9223372036854775807}] " of
  Ok (Cons (RepeatedFrames 8 9223372036854775807) Nil) ->
    if not (invalid "[1,{\"$tag\":2,\"period\":9,\"omitted\":1}]") then 1
    else if not (invalid "[1,{\"$tag\":2,\"period\":1,\"omitted\":0}]") then 2
    else if not (invalid "[1,{\"$tag\":2,\"period\":1,\"omitted\":9223372036854775808}]") then 3
    else if not (invalid "[1,{\"$tag\":2,\"period\":1}]") then 4
    else if not (invalid "[1,{\"$tag\":4}]") then 5
    else if not (invalid "[0] null" && invalid "[0,1]" && invalid "[-1]" && invalid "[1]") then 6
    else 7
  _ -> 8
"#;
    assert_eq!(run_program("serde-json-external", source), 7);
}

#[test]
fn registry_reconstructs_live_heterogeneous_causes_and_metadata() {
    let source = r#"
import data/serde
import data/serde/json
import data/serde/binary
import data/core (List, Nil, Cons, Result, Ok, Err)
import effect/throw
import data/option (Some)

data Inner
  | Refused: I64 -> Trace -> Inner

data Context
  | Account: String -> Context

extend AttachmentValue | InnerValue Inner | ContextValue Context

instance Serialize_Inner: Serialize Inner
  serialize-into sink x = case x of Refused n trace -> serialize-into sink (n, trace)

instance Deserialize_Inner: Deserialize Inner
  deserialize-from src = do
    pair <- deserialize-from src
    case pair of (n, trace) -> pure (Refused n trace)

instance Serialize_Context: Serialize Context
  serialize-into sink x = case x of Account name -> sink.ser-string name

instance Deserialize_Context: Deserialize Context
  deserialize-from src = do
    name <- src.de-string ()
    pure (Account name)

registry: TypeRegistry
registry = register-type "Main.Inner" InnerValue (register-type "Main.Context" ContextValue empty-registry)

original: Caught Bool
original =
  let context = attachment "Main.Context" ContextValue (Account "blue")
      cause = attachment "Main.Inner" InnerValue (Refused 19 (MkTrace [Metadata context]))
  in MkCaught False (MkTrace [Cause cause (MkTrace [Metadata context])])

matches: Result String (Caught Bool) -> Bool
matches result = case result of
  Ok (MkCaught False (MkTrace (Cons (Cause a (MkTrace (Cons (Metadata b) Nil))) Nil))) ->
    case (attachment-value a, attachment-value b) of
      (Some (InnerValue (Refused 19 (MkTrace (Cons (Metadata nested) Nil)))), Some (ContextValue (Account name))) ->
        case attachment-value nested of
          Some (ContextValue (Account inner)) -> name == "blue" && inner == name
          _ -> False
      _ -> False
  _ -> False
unknown: Result String (Caught Bool) -> Bool
unknown result = case result of
  Err msg -> msg == "unregistered trace payload"
  _ -> False

main: Int
main = case (encode-binary original, encode-json original) of
  (Ok bytes, Ok json) ->
    if not (matches (decode-binary-with registry bytes)) then 1
    else if not (matches (decode-json-with registry json)) then 2
    else if unknown (decode-json json) && unknown (decode-binary bytes) then 7 else 3
  _ -> 4
"#;
    assert_eq!(run_program("serde-registry", source), 7);
}

#[test]
fn extension_cannot_add_a_variant_to_a_closed_trace() {
    let source = r#"
import effect/throw
extend Trace | ForgedTrace String
main: Int
main = 0
"#;
    let error = common::source_frontend::check_sources(source, "closed-trace").unwrap_err();
    assert!(error.contains("E-OPEN-NOT-OPEN"), "{error}");
}

#[test]
fn traced_parameters_are_live_but_redacted_values_never_reach_a_codec() {
    let source = r#"
import data/serde
import data/serde/binary
import data/serde/json
import data/core (List, Nil, Cons, Result, Ok, Err, Option, Some, None)
import effect/throw

#[redact]
data Credential a
  | Password: a -> Credential a

data Account
  | Account: I64 -> Account

extend AttachmentValue | AccountValue Account

instance Serialize_Account: Serialize Account
  serialize-into sink value = case value of Account n -> sink.ser-i64 n

instance Deserialize_Account: Deserialize Account
  deserialize-from src = do
    n <- src.de-i64 ()
    pure (Account n)

instance Throwable_Account: Throwable Account
  throwable-attachment value = attachment "Main.Account" AccountValue value

#[trace]
login: Account -> Credential String -> [Throw Bool] Int
login (Account n) _ = if n == 41 then throw True else 0

#[trace]
#[redact]
private-login: Account -> [Throw Bool] Int
private-login account = login account (Password "never-export-this")

capture: Account -> Caught Bool
capture account = try (do
    n <- private-login account
    throw False)
  catch
    True with tr -> MkCaught True tr
    False -> MkCaught False empty-trace

valid: Result String (Caught Bool) -> Bool
valid result = case result of
  Ok (MkCaught True (MkTrace segments)) -> case segments of
    Cons (MkTraceSegment _ _ _) (Cons (Metadata RedactedAttachment) (Cons (Metadata entry) rest)) -> case rest of
      Cons (MkTraceSegment _ _ _) (Cons (Metadata RedactedAttachment) (Cons (MkTraceSegment _ _ _) Nil)) -> case attachment-value entry of
        Some (AccountValue (Account 41)) -> True
        _ -> False
      _ -> False
    _ -> False
  _ -> False

registry: TypeRegistry
registry = register-type "Main.Account" AccountValue empty-registry

main: Int
main = case capture (Account 1) of
  MkCaught False (MkTrace Nil) -> let report = capture (Account 41) in
    case (encode-binary report, encode-json report) of
      (Ok bytes, Ok json) -> if valid (Ok report) && valid (decode-binary-with registry bytes) && valid (decode-json-with registry json) then 7 else 1
      _ -> 2
  _ -> 3
"#;
    assert_eq!(run_program("serde-trace-attrs", source), 7);
}

#[test]
fn translated_cause_survives_partial_rethrow_but_not_recovery() {
    let source = r#"
import data/serde
import data/serde/binary
import data/serde/json
import data/core (List, Nil, Cons, Result, Ok, Err, Option, Some, None)
import effect/throw

data Inner
  | Refused: I64 -> Inner

data Outer
  | Failed: Int -> Outer

extend AttachmentValue | OriginalError Inner

instance Serialize_Inner: Serialize Inner
  serialize-into sink inner = case inner of Refused n -> sink.ser-i64 n

instance Deserialize_Inner: Deserialize Inner
  deserialize-from src = do
    n <- src.de-i64 ()
    pure (Refused n)

instance Throwable_Inner: Throwable Inner
  throwable-attachment inner = attachment "Main.Inner" OriginalError inner

translated: Bool -> [Throw Outer] Int
translated recover = try
    throw (Refused 41)
  catch
    Refused n -> if recover then 5 else throw (Failed 9)

partial: Bool -> [Throw Outer] Int
partial recover = try
    translated recover
  catch
    Failed 0 -> 6

capture: Bool -> Caught Bool
capture recover = try (do
    n <- partial recover
    throw (Failed n))
  catch
    Failed n with trace -> MkCaught (n == 9) trace

has-cause: List TraceSegment -> Bool
has-cause segments = case segments of
  Cons (Cause entry (MkTrace (Cons (MkTraceSegment _ _ _) Nil))) Nil -> case attachment-value entry of
    Some (OriginalError (Refused 41)) -> True
    _ -> False
  Cons (MkTraceSegment _ _ _) rest -> has-cause rest
  _ -> False

valid: Result String (Caught Bool) -> Bool
valid result = case result of
  Ok (MkCaught True (MkTrace segments)) -> has-cause segments
  _ -> False

registry: TypeRegistry
registry = register-type "Main.Inner" OriginalError empty-registry

main: Int
main = case capture True of
  MkCaught False (MkTrace (Cons (MkTraceSegment _ _ _) Nil)) -> case try-result (translated False) of
    Err (Failed 9) -> case (encode-binary (capture False), encode-json (capture False)) of
      (Ok bytes, Ok json) -> if valid (decode-binary-with registry bytes) && valid (decode-json-with registry json) then 7 else 1
      _ -> 2
    _ -> 3
  _ -> 4
"#;
    assert_eq!(run_program("serde-translated", source), 7);
}
