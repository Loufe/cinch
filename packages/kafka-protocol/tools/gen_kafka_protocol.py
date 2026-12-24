#!/usr/bin/env python3
"""Generate Cinch Kafka wire-protocol modules from upstream Apache Kafka JSON schemas.

Reads every *.json message definition in data/kafka-protocol-schemas/ and emits:
  - kafka/protocol/generated/<message-name>.cinch (one module per schema)
  - kafka/protocol/api-versions.cinch (API key -> metadata table for all messages)

Usage:
  python3 tools/gen_kafka_protocol.py [--schemas DIR] [--out-dir DIR]
"""

from __future__ import annotations

import argparse
import glob
import json
import os
import re
import textwrap
from pathlib import Path

CINCH_KEYWORDS = {
    "module", "where", "data", "record", "codata", "effect", "signature",
    "instance", "implicit", "import", "as", "type", "opaque", "forall",
    "Sigma", "using", "in", "let", "letrec", "if", "then", "else", "case",
    "of", "do", "handle", "with", "rewrite", "prim", "law", "target",
    "justify", "match", "replace", "require", "upgrade", "contract", "to",
    "generate", "quoteDecls", "foreign", "export", "ccall", "component",
    "proof", "spec", "stage", "corec", "macro", "infix", "infixl", "infixr",
    "erased", "own", "return", "resume", "when", "hiding", "refined",
}

PRIMITIVES = {
    "bool", "int8", "int16", "int32", "int64",
    "uint16", "uint32", "string", "bytes", "records", "uuid", "float64",
}


def strip_json_comments(text: str) -> str:
    out = []
    for line in text.splitlines():
        in_str = False
        esc = False
        cut = len(line)
        i = 0
        while i < len(line):
            c = line[i]
            if esc:
                esc = False
            elif c == "\\":
                esc = True
            elif c == '"':
                in_str = not in_str
            elif not in_str and c == "/" and i + 1 < len(line) and line[i + 1] == "/":
                cut = i
                break
            i += 1
        out.append(line[:cut])
    return "\n".join(out)


def to_kebab(name: str) -> str:
    # Handle acronyms cleanly: TopicId -> topic-id, KRaftVersion -> kraft-version, ACLs -> acls
    s = re.sub(r"([A-Z]+)([A-Z][a-z])", r"\1-\2", name)
    s = re.sub(r"([a-z0-9])([A-Z])", r"\1-\2", s)
    s = s.replace("_", "-").lower()
    s = re.sub(r"-+", "-", s).strip("-")
    # Cinch lexes `-<digit>` as minus operator + numeral, so fuse hyphen before digits.
    s = re.sub(r"-([0-9])", r"\1", s)
    if s in CINCH_KEYWORDS:
        return s + "-val"
    return s


def module_file_name(name: str) -> str:
    # Kafka writes the acronym `KRaft`; its module path keeps it one word.
    return to_kebab(name.replace("KRaft", "Kraft"))


# The message whose module is being generated.
module_tag = ""


def member(verb: str, struct: str) -> str:
    """The name of a struct's `verb` function, without repeating its module.

    The message itself gets the bare verb (`fetch-request/put`), and a nested
    struct drops the module's own prefix (`fetch-request/put-replica-state`).
    """
    kebab = to_kebab(struct)
    if kebab == module_tag:
        return verb
    return f"{verb}-{kebab.removeprefix(module_tag + '-')}"


def to_type_name(name: str) -> str:
    if not name:
        return name
    return name[0].upper() + name[1:]


def parse_version_spec(spec: str):
    """Return ('none',), ('exact', v), ('range', lo, hi), or ('from', lo)."""
    if spec is None or spec == "none":
        return ("none",)
    spec = spec.strip()
    if spec.endswith("+"):
        return ("from", int(spec[:-1]))
    if "-" in spec:
        lo, hi = spec.split("-", 1)
        return ("range", int(lo), int(hi))
    return ("exact", int(spec))


def parse_flexible_threshold(spec: str):
    p = parse_version_spec(spec)
    if p[0] == "from":
        return p[1]
    if p[0] == "range":
        return p[1]
    if p[0] == "exact":
        return p[1]
    return None


def version_bounds(spec: str):
    p = parse_version_spec(spec)
    if p[0] == "none":
        return None
    if p[0] == "exact":
        return (p[1], p[1])
    if p[0] == "range":
        return (p[1], p[2])
    if p[0] == "from":
        return (p[1], 32767)
    return None


def version_guard_expr(spec_str: str, ver_var: str = "ver") -> str | None:
    p = parse_version_spec(spec_str)
    if p[0] == "none":
        return "False"
    if p[0] == "from":
        if p[1] == 0:
            return None
        return f"ge-i16 {ver_var} {p[1]}"
    if p[0] == "exact":
        return f"eq-i16 {ver_var} {p[1]}"
    if p[0] == "range":
        lo, hi = p[1], p[2]
        if lo == 0:
            return f"le-i16 {ver_var} {hi}"
        return f"(ge-i16 {ver_var} {lo} && le-i16 {ver_var} {hi})"
    return None


def parse_field_type(field: dict):
    """Return ('prim', t), ('array', inner), or ('struct', name)."""
    ft = field.get("type")
    if ft is None:
        return ("struct", to_type_name(field["name"]))
    if ft.startswith("[]"):
        inner_str = ft[2:]
        if inner_str == "records":
            inner = ("prim", "bytes")
        elif inner_str in PRIMITIVES:
            inner = ("prim", inner_str)
        else:
            inner = ("struct", to_type_name(inner_str))
        return ("array", inner)
    if ft == "records":
        return ("prim", "bytes")
    if ft in PRIMITIVES:
        return ("prim", ft)
    return ("struct", to_type_name(ft))


def is_nullable(field: dict) -> bool:
    nv = field.get("nullableVersions")
    return nv is not None and nv != "none"


def is_tagged(field: dict) -> bool:
    return "tag" in field and field["tag"] is not None


def field_tag_num(field: dict) -> int:
    t = field["tag"]
    return int(t)


def field_uses_compact(field: dict, flex_ver: int | None) -> bool:
    if field.get("flexibleVersions") == "none":
        return False
    return flex_ver is not None


def cinch_type_of(ftype, nullable: bool) -> str:
    kind = ftype[0]
    if kind == "prim":
        p = ftype[1]
        return {
            "bool": "Bool",
            "int8": "I8",
            "int16": "I16",
            "int32": "I32",
            "int64": "I64",
            "uint16": "U16",
            "uint32": "U32",
            "float64": "F64",
            "string": "KafkaString",
            "bytes": "KafkaBytes",
            "uuid": "Uuid",
        }[p]
    if kind == "struct":
        sname = ftype[1]
        if nullable:
            return f"Nullable {sname}"
        return sname
    if kind == "array":
        inner_ty = cinch_type_of(ftype[1], False)
        if " " in inner_ty:
            return f"KafkaArray ({inner_ty})"
        return f"KafkaArray {inner_ty}"
    raise ValueError(f"Unsupported type: {ftype}")


def parse_int_literal(val, bits: int, signed: bool) -> str:
    if isinstance(val, int) and not isinstance(val, bool):
        n = val
    elif isinstance(val, str):
        s = val.strip()
        try:
            n = int(s, 0)
        except ValueError:
            return "0"
    else:
        return "0"
    if signed:
        lo = -(1 << (bits - 1))
        hi = (1 << (bits - 1)) - 1
    else:
        lo = 0
        hi = (1 << bits) - 1
    if n < lo or n > hi:
        return "0"
    return str(n)


def cinch_default_of(field: dict) -> str:
    ftype = parse_field_type(field)
    nullable = is_nullable(field)
    raw_def = field.get("default")
    kind = ftype[0]

    if kind == "prim":
        p = ftype[1]
        if p == "bool":
            if raw_def is True or (isinstance(raw_def, str) and raw_def.lower() == "true"):
                return "True"
            return "False"
        if p == "int8":
            return parse_int_literal(raw_def, 8, True)
        if p == "int16":
            return parse_int_literal(raw_def, 16, True)
        if p == "int32":
            return parse_int_literal(raw_def, 32, True)
        if p == "int64":
            return parse_int_literal(raw_def, 64, True)
        if p == "uint16":
            return parse_int_literal(raw_def, 16, False)
        if p == "uint32":
            return parse_int_literal(raw_def, 32, False)
        if p == "float64":
            if isinstance(raw_def, (int, float)) and not isinstance(raw_def, bool):
                v = float(raw_def)
                return repr(v)
            if isinstance(raw_def, str):
                try:
                    return repr(float(raw_def))
                except ValueError:
                    return "0.0"
            return "0.0"
        if p == "string":
            if raw_def == "null" or (raw_def is None and nullable):
                return "null-kafka-string"
            if isinstance(raw_def, str):
                esc = raw_def.replace("\\", "\\\\").replace('"', '\\"')
                return f'mk-kafka-string "{esc}"'
            return 'mk-kafka-string ""'
        if p == "bytes":
            if raw_def == "null" or nullable:
                return "null-kafka-bytes"
            return "mk-kafka-bytes (new 0)"
        if p == "uuid":
            return "null-uuid"
    if kind == "struct":
        sname = ftype[1]
        if nullable:
            return "Null"
        return member("default", sname)
    if kind == "array":
        if raw_def == "null" or nullable:
            return "null-kafka-array"
        return "empty-kafka-array"
    raise ValueError(f"Unsupported default for {field}")


def collect_structs(schema: dict):
    """Collect (struct_name, fields) in topological declaration order (children before parents)."""
    out = []
    seen = set()

    def walk(fields):
        for f in fields:
            if "fields" in f and f["fields"] is not None:
                ftype = parse_field_type(f)
                if ftype[0] == "struct":
                    sname = ftype[1]
                elif ftype[0] == "array" and ftype[1][0] == "struct":
                    sname = ftype[1][1]
                else:
                    continue
                walk(f["fields"])
                if sname not in seen:
                    seen.add(sname)
                    out.append((sname, f["fields"]))

    for cs in schema.get("commonStructs", []):
        cname = to_type_name(cs["name"])
        walk(cs.get("fields", []))
        if cname not in seen:
            seen.add(cname)
            out.append((cname, cs.get("fields", [])))

    walk(schema.get("fields", []))
    return out


def elem_put_expr(inner, flex_ver: int | None, force_compact: bool = False) -> str:
    kind = inner[0]
    if kind == "prim":
        p = inner[1]
        if p == "bool":
            return "put-bool"
        if p == "int8":
            return "put-i8"
        if p == "int16":
            return "put-i16-be"
        if p == "int32":
            return "put-i32-be"
        if p == "int64":
            return "put-i64-be"
        if p == "uint16":
            return "put-u16-be"
        if p == "uint32":
            return "put-u32-be"
        if p == "float64":
            return "put-f64-be"
        if p == "uuid":
            return "put-kafka-uuid"
        if p == "string":
            if force_compact:
                return "put-compact-kafka-string"
            if flex_ver is not None:
                return f"(put-versioned-string ver {flex_ver})"
            return "put-kafka-string"
        if p == "bytes":
            if force_compact:
                return "put-compact-kafka-bytes"
            if flex_ver is not None:
                return f"(put-versioned-bytes ver {flex_ver})"
            return "put-kafka-bytes"
    if kind == "struct":
        sname = inner[1]
        return f"({member('put', sname)} ver)"
    raise ValueError(f"Unsupported array elem put: {inner}")


def elem_get_expr(inner, flex_ver: int | None, force_compact: bool = False) -> str:
    kind = inner[0]
    if kind == "prim":
        p = inner[1]
        if p == "bool":
            return "get-bool"
        if p == "int8":
            return "get-i8"
        if p == "int16":
            return "get-i16-be"
        if p == "int32":
            return "get-i32-be"
        if p == "int64":
            return "get-i64-be"
        if p == "uint16":
            return "get-u16-be"
        if p == "uint32":
            return "get-u32-be"
        if p == "float64":
            return "get-f64-be"
        if p == "uuid":
            return "get-kafka-uuid"
        if p == "string":
            if force_compact:
                return "get-compact-kafka-string"
            if flex_ver is not None:
                return f"(get-versioned-string ver {flex_ver})"
            return "get-kafka-string"
        if p == "bytes":
            if force_compact:
                return "get-compact-kafka-bytes"
            if flex_ver is not None:
                return f"(get-versioned-bytes ver {flex_ver})"
            return "get-kafka-bytes"
    if kind == "struct":
        sname = inner[1]
        return f"({member('get', sname)} ver)"
    raise ValueError(f"Unsupported array elem get: {inner}")


def field_put_fn(f: dict, flex_ver: int | None, force_compact: bool = False) -> str:
    """Return a function of type `BytesBuilder %1 -> FieldType -> BytesBuilder`."""
    ftype = parse_field_type(f)
    nullable = is_nullable(f)
    kind = ftype[0]
    if kind == "prim":
        p = ftype[1]
        if p == "bool":
            return "put-bool"
        if p == "int8":
            return "put-i8"
        if p == "int16":
            return "put-i16-be"
        if p == "int32":
            return "put-i32-be"
        if p == "int64":
            return "put-i64-be"
        if p == "uint16":
            return "put-u16-be"
        if p == "uint32":
            return "put-u32-be"
        if p == "float64":
            return "put-f64-be"
        if p == "uuid":
            return "put-kafka-uuid"
        if p == "string":
            if force_compact:
                return "put-compact-kafka-string"
            if field_uses_compact(f, flex_ver):
                return f"(put-versioned-string ver {flex_ver})"
            return "put-kafka-string"
        if p == "bytes":
            if force_compact:
                return "put-compact-kafka-bytes"
            if field_uses_compact(f, flex_ver):
                return f"(put-versioned-bytes ver {flex_ver})"
            return "put-kafka-bytes"
    if kind == "struct":
        sname = ftype[1]
        fn = f"({member('put', sname)} ver)"
        if nullable:
            return f"(put-nullable-struct {fn})"
        return fn
    if kind == "array":
        ep = elem_put_expr(ftype[1], flex_ver, force_compact=force_compact)
        if force_compact:
            return f"(put-compact-array {ep})"
        if field_uses_compact(f, flex_ver):
            return f"(put-versioned-array ver {flex_ver} {ep})"
        return f"(put-kafka-array {ep})"
    raise ValueError(f"Unsupported field put fn: {f}")


def field_put_expr(f: dict, bb_var: str, val_expr: str, flex_ver: int | None, force_compact: bool = False) -> str:
    fn = field_put_fn(f, flex_ver, force_compact=force_compact)
    return f"{fn} {bb_var} {val_expr}"


def field_get_expr(f: dict, pos_var: str, flex_ver: int | None, force_compact: bool = False) -> str:
    ftype = parse_field_type(f)
    nullable = is_nullable(f)
    kind = ftype[0]
    if kind == "prim":
        p = ftype[1]
        if p == "bool":
            return f"get-bool buf {pos_var} end"
        if p == "int8":
            return f"get-i8 buf {pos_var} end"
        if p == "int16":
            return f"get-i16-be buf {pos_var} end"
        if p == "int32":
            return f"get-i32-be buf {pos_var} end"
        if p == "int64":
            return f"get-i64-be buf {pos_var} end"
        if p == "uint16":
            return f"get-u16-be buf {pos_var} end"
        if p == "uint32":
            return f"get-u32-be buf {pos_var} end"
        if p == "float64":
            return f"get-f64-be buf {pos_var} end"
        if p == "uuid":
            return f"get-kafka-uuid buf {pos_var} end"
        if p == "string":
            if force_compact:
                return f"(case get-compact-string buf {pos_var} end of Err err -> Err err; Ok (cs, np) -> Ok (from-compact-string cs, np))"
            if field_uses_compact(f, flex_ver):
                return f"get-versioned-string ver {flex_ver} buf {pos_var} end"
            return f"get-kafka-string buf {pos_var} end"
        if p == "bytes":
            if force_compact:
                return f"(case get-compact-bytes buf {pos_var} end of Err err -> Err err; Ok (cb, np) -> Ok (from-bytes cb, np))"
            if field_uses_compact(f, flex_ver):
                return f"get-versioned-bytes ver {flex_ver} buf {pos_var} end"
            return f"get-kafka-bytes buf {pos_var} end"
    if kind == "struct":
        sname = ftype[1]
        fn = f"{member('get', sname)} ver"
        if nullable:
            return f"get-nullable-struct ({fn}) buf {pos_var} end"
        return f"{fn} buf {pos_var} end"
    if kind == "array":
        eg = elem_get_expr(ftype[1], flex_ver, force_compact=force_compact)
        if force_compact:
            return f"get-compact-array {eg} buf {pos_var} end"
        if field_uses_compact(f, flex_ver):
            return f"get-versioned-array ver {flex_ver} {eg} buf {pos_var} end"
        return f"get-kafka-array {eg} buf {pos_var} end"
    raise ValueError(f"Unsupported field get: {f}")


def emit_struct_code(sname: str, fields: list, flex_ver: int | None) -> list[str]:
    lines = []
    default, put, get = (member(verb, sname) for verb in ("default", "put", "get"))
    regular = [f for f in fields if not is_tagged(f)]
    tagged = [f for f in fields if is_tagged(f)]

    # 1. Type declaration
    if len(fields) == 0:
        lines.append(f"data {sname}")
        lines.append(f"  | {sname}: {sname}")
        lines.append("")
        lines.append(f"{default}: {sname}")
        lines.append(f"{default} = {sname}")
        lines.append("")
    else:
        lines.append(f"data {sname} = {{")
        for f in fields:
            fk = to_kebab(f["name"])
            fty = cinch_type_of(parse_field_type(f), is_nullable(f))
            lines.append(f"  {fk}: {fty},")
        lines.append("")
        lines.append("}")
        lines.append(f"{default}: {sname}")
        assigns = [f"{to_kebab(f['name'])} = {cinch_default_of(f)}" for f in fields]
        lines.append(f"{default} = {sname} {{ " + ", ".join(assigns) + " }")
        lines.append("")

    # 2. Encoder: put-<sk>: I16 -> BytesBuilder %1 -> <SName> -> BytesBuilder
    lines.append(f"{put}: I16 -> BytesBuilder %1 -> {sname} -> BytesBuilder")
    lines.append(f"{put} ver bb0 msg =")
    cur_bb = "bb0"
    for idx, f in enumerate(regular):
        nxt_bb = f"bb{idx + 1}"
        fk = to_kebab(f["name"])
        guard = version_guard_expr(f.get("versions", "0+"), "ver")
        put_e = field_put_expr(f, cur_bb, f"msg.{fk}", flex_ver, force_compact=False)
        if guard is None:
            lines.append(f"  let {nxt_bb} = {put_e} in")
        else:
            lines.append(f"  let {nxt_bb} = if {guard} then {put_e} else {cur_bb} in")
        cur_bb = nxt_bb

    if flex_ver is None:
        lines.append(f"  {cur_bb}")
    elif len(tagged) == 0:
        lines.append(f"  if ge-i16 ver {flex_ver} then put-empty-tagged-fields {cur_bb} else {cur_bb}")
    else:
        lines.append(f"  if ge-i16 ver {flex_ver} then")
        lines.append(f"    let tf0 = empty-tagged-fields in")
        cur_tf = "tf0"
        for tidx, tf in enumerate(tagged):
            nxt_tf = f"tf{tidx + 1}"
            fk = to_kebab(tf["name"])
            tnum = field_tag_num(tf)
            tguard = version_guard_expr(tf.get("taggedVersions", f"{flex_ver}+"), "ver")
            ftype = parse_field_type(tf)
            # For uuid tagged fields, skip emitting if default null
            extra_cond = None
            if ftype == ("prim", "uuid"):
                extra_cond = f"not (equal (un-kafka-uuid msg.{fk}) nil)"
            if tguard is None and extra_cond is None:
                cond = None
            elif tguard is None:
                cond = extra_cond
            elif extra_cond is None:
                cond = tguard
            else:
                cond = f"({tguard} && {extra_cond})"
            payload_fn = field_put_fn(tf, flex_ver, force_compact=True)
            insert_e = f"insert-tagged-field {tnum} (run-put-with {payload_fn} msg.{fk}) {cur_tf}"
            if cond is None:
                lines.append(f"    let {nxt_tf} = {insert_e} in")
            else:
                lines.append(f"    let {nxt_tf} = if {cond} then {insert_e} else {cur_tf} in")
            cur_tf = nxt_tf
        lines.append(f"    put-tagged-fields {cur_bb} {cur_tf}")
        lines.append(f"  else {cur_bb}")
    lines.append("")

    # 3. Decoder: get-<sk>: I16 -> Bytes -> I64 -> I64 -> Result Error (<SName>, I64)
    lines.append(f"{get}: I16 -> Bytes -> I64 -> I64 -> Result Error ({sname}, I64)")
    lines.append(f"{get} ver buf p0 end =")
    indent = "  "
    cur_p = "p0"
    var_map = {}

    for idx, f in enumerate(regular):
        nxt_p = f"p{idx + 1}"
        fvar = f"v{idx}"
        var_map[f["name"]] = fvar
        guard = version_guard_expr(f.get("versions", "0+"), "ver")
        get_e = field_get_expr(f, cur_p, flex_ver, force_compact=False)
        def_e = cinch_default_of(f)
        if guard is None:
            lines.append(f"{indent}case {get_e} of")
        else:
            lines.append(f"{indent}case (if {guard} then {get_e} else Ok ({def_e}, {cur_p})) of")
        lines.append(f"{indent}  Err e -> Err e")
        lines.append(f"{indent}  Ok ({fvar}, {nxt_p}) ->")
        indent += "    "
        cur_p = nxt_p

    # Tagged fields trailer
    if flex_ver is None:
        final_p = cur_p
    elif len(tagged) == 0:
        final_p = "p-tags"
        lines.append(f"{indent}case (if ge-i16 ver {flex_ver} then skip-tagged-fields buf {cur_p} end else Ok {cur_p}) of")
        lines.append(f"{indent}  Err e -> Err e")
        lines.append(f"{indent}  Ok {final_p} ->")
        indent += "    "
    else:
        final_p = "p-tags"
        lines.append(f"{indent}case (if ge-i16 ver {flex_ver} then get-tagged-fields buf {cur_p} end else Ok (empty-tagged-fields, {cur_p})) of")
        lines.append(f"{indent}  Err e -> Err e")
        lines.append(f"{indent}  Ok (tmap, {final_p}) ->")
        indent += "    "
        for tidx, tf in enumerate(tagged):
            tvar = f"tv{tidx}"
            var_map[tf["name"]] = tvar
            tnum = field_tag_num(tf)
            tguard = version_guard_expr(tf.get("taggedVersions", f"{flex_ver}+"), "ver")
            def_e = cinch_default_of(tf)
            get_e = field_get_expr(tf, "0", flex_ver, force_compact=True)
            # Decode from raw tagged bytes (substituting buf/end with tb/bytes-len-i64 tb)
            decode_body = f"run-get (\\buf _p end -> {get_e}) tb"
            if tguard is None:
                lookup_expr = (
                    f"case lookup-tagged-field {tnum} tmap of "
                    f"None -> {def_e}; "
                    f"Some tb -> case {decode_body} of Ok x -> x; Err _ -> {def_e}"
                )
            else:
                lookup_expr = (
                    f"if {tguard} then "
                    f"(case lookup-tagged-field {tnum} tmap of "
                    f"None -> {def_e}; "
                    f"Some tb -> case {decode_body} of Ok x -> x; Err _ -> {def_e}) "
                    f"else {def_e}"
                )
            lines.append(f"{indent}let {tvar} = {lookup_expr} in")

    if len(fields) == 0:
        lines.append(f"{indent}Ok ({sname}, {final_p})")
    else:
        assigns = [f"{to_kebab(f['name'])} = {var_map[f['name']]}" for f in fields]
        lines.append(f"{indent}Ok ({sname} {{ " + ", ".join(assigns) + f" }}, {final_p})")
    lines.append("")
    return lines


def emitted_names(*names: str) -> list[str]:
    return [n for group in names for n in group.split()]


# Imports every message module takes whole, and imports whose names it selects
# only when its body uses them. `None` marks a whole import kept in its place.
MESSAGE_IMPORTS: list[tuple[str, list[str] | None]] = [
    ("import data/bool", None),
    ("import data/bytes hiding (get-u8)", None),
    ("import data/bytes-builder", ["BytesBuilder"]),
    ("import data/core", None),
    ("import data/list hiding (Nil, Cons, List)", None),
    ("import data/machine", None),
    ("import data/option hiding (from-list, map)", None),
    ("import data/result hiding (from, map)", None),
    ("import data/string hiding (find-substring-from, find-byte-from, load-u128-at, load-le64-at, length, get-u8-at, concat, compare)", None),
    ("import data/uuid", ["nil", "equal"]),
    ("import kafka/protocol/primitives", emitted_names(
        "Nullable Null NotNull",
        "KafkaString mk-kafka-string null-kafka-string from-compact-string",
        "KafkaBytes mk-kafka-bytes null-kafka-bytes from-bytes",
        "KafkaArray empty-kafka-array null-kafka-array",
        "Uuid un-kafka-uuid null-uuid empty-tagged-fields lookup-tagged-field insert-tagged-field",
    )),
    ("import kafka/protocol/wire", emitted_names(
        "Error UnsupportedVersion",
        "put-bool put-i8 put-i16-be put-i32-be put-i64-be put-u16-be put-u32-be put-f64-be run-put-with",
        "get-bool get-i8 get-i16-be get-i32-be get-i64-be get-u16-be get-u32-be get-f64-be run-get",
    )),
    ("import kafka/protocol/wire/primitives", None),
    ("import kafka/protocol/message", ["Meta", "Message", "WireCodec"]),
]


def message_imports(body: list[str]) -> list[str]:
    """Import exactly the selected names the body uses."""
    code = re.sub(r'"[^"]*"', '""', "\n".join(body))
    used = set(re.findall(r"(?<![\w.-])[A-Za-z][\w-]*", code))
    out = []
    for statement, names in MESSAGE_IMPORTS:
        if names is None:
            out.append(statement)
            continue
        chosen = [n for n in names if n in used]
        if not chosen:
            continue
        line = f"{statement} ({', '.join(chosen)})"
        if len(line) <= 111:
            out.append(line)
        else:
            wrapped = textwrap.wrap(", ".join(chosen) + ")", 101, break_on_hyphens=False)
            out.extend([f"{statement} (", *(f"  {part}" for part in wrapped)])
    return out


REGISTRY_IMPORTS = [
    "import data/list as list",
    "import data/bool",
    "import data/core",
    "import data/list hiding (Nil, Cons, List)",
    "import data/machine",
    "import data/option hiding (map)",
    "import data/string hiding (length, concat)",
    "import kafka/protocol/message",
]


def generate_module(schema: dict, colliding_structs: set[str]) -> str:
    name = to_type_name(schema["name"])
    nk = to_kebab(name)
    global module_tag
    module_tag = nk
    api_key = schema.get("apiKey")
    valid_str = schema.get("validVersions", "none")
    flex_str = schema.get("flexibleVersions", "none")
    flex_ver = parse_flexible_threshold(flex_str)
    vbounds = version_bounds(valid_str)

    # Disambiguate nested struct names that collide across different generated modules
    # so `cinch pkg` can build a single package object without unqualified import clashes.
    def rename_struct(sname: str) -> str:
        if sname != name and sname in colliding_structs:
            return f"{name}{sname}"
        return sname

    def rewrite_fields(fs: list) -> list:
        out = []
        for f in fs:
            nf = dict(f)
            ft = nf.get("type")
            if ft is None:
                nf["type"] = rename_struct(to_type_name(nf["name"]))
            elif ft.startswith("[]"):
                inner = ft[2:]
                if inner not in PRIMITIVES:
                    nf["type"] = "[]" + rename_struct(to_type_name(inner))
            elif ft not in PRIMITIVES:
                nf["type"] = rename_struct(to_type_name(ft))
            if "fields" in nf and nf["fields"] is not None:
                nf["fields"] = rewrite_fields(nf["fields"])
            out.append(nf)
        return out

    rewritten_schema = dict(schema)
    rewritten_schema["fields"] = rewrite_fields(schema.get("fields", []))
    new_cs = []
    for cs in schema.get("commonStructs", []):
        ncs = dict(cs)
        ncs["name"] = rename_struct(to_type_name(cs["name"]))
        ncs["fields"] = rewrite_fields(cs.get("fields", []))
        new_cs.append(ncs)
    rewritten_schema["commonStructs"] = new_cs

    structs = collect_structs(rewritten_schema)
    fields = rewritten_schema.get("fields", [])

    # Collect exports
    exports = []
    for sname, sfields in structs:
        exports.extend([f"{sname} (..)", *(member(verb, sname) for verb in ("default", "put", "get"))])
    exports.extend([
        f"{name} (..)", "default", "put", "get",
        "encode", "decode",
        f"{nk}-meta", "min-version", "max-version",
    ])

    lines = []
    lines.append(f"-- | Auto-generated Kafka wire protocol module: {name}.")
    if api_key is not None:
        lines.append(f"-- API key: {api_key} | Valid versions: {valid_str} | Flexible versions: {flex_str}")
    else:
        lines.append(f"-- Valid versions: {valid_str} | Flexible versions: {flex_str}")
    lines.append("")
    imports_at = len(lines)
    lines.append("")
    for chunk_i in range(0, len(exports), 6):
        lines.append("export " + ", ".join(exports[chunk_i:chunk_i + 6]))
    lines.append("")

    # Emit nested and common structs first (children before parents)
    for sname, sfields in structs:
        lines.extend(emit_struct_code(sname, sfields, flex_ver))

    # Emit top-level message struct + put + get
    lines.extend(emit_struct_code(name, fields, flex_ver))

    # Metadata constants
    min_v = vbounds[0] if vbounds is not None else -1
    max_v = vbounds[1] if vbounds is not None else -1
    api_k = api_key if api_key is not None else -1
    flex_opt = f"Some {flex_ver}" if flex_ver is not None else "None"

    lines.append(f"min-version: I16")
    lines.append(f"min-version = {min_v}")
    lines.append("")
    lines.append(f"max-version: I16")
    lines.append(f"max-version = {max_v}")
    lines.append("")
    lines.append(f"{nk}-meta: Meta")
    lines.append(f"{nk}-meta = Meta {{ api-key = {api_k}, min-version = {min_v}, max-version = {max_v}, flexible-version = {flex_opt} }}")
    lines.append("")

    # Top-level encode/decode with version range check
    lines.append(f"encode: I16 -> {name} -> Result Error Bytes")
    if vbounds is None:
        lines.append(f'encode ver _ = Err (UnsupportedVersion "{name}" ver)')
    else:
        lines.append(f"encode ver msg =")
        lines.append(f"  if ge-i16 ver {min_v} && le-i16 ver {max_v} then")
        lines.append(f"    Ok (run-put-with (put ver) msg)")
        lines.append(f"  else")
        lines.append(f'    Err (UnsupportedVersion "{name}" ver)')
    lines.append("")

    lines.append(f"decode: I16 -> Bytes -> Result Error {name}")
    if vbounds is None:
        lines.append(f'decode ver _ = Err (UnsupportedVersion "{name}" ver)')
    else:
        lines.append(f"decode ver buf =")
        lines.append(f"  if ge-i16 ver {min_v} && le-i16 ver {max_v} then")
        lines.append(f"    run-get (get ver) buf")
        lines.append(f"  else")
        lines.append(f'    Err (UnsupportedVersion "{name}" ver)')
    lines.append("")

    # Type class instances
    lines.append(f"instance KafkaMessage_{name}: Message {name}")
    lines.append(f"  message-meta _ = {nk}-meta")
    lines.append("")
    lines.append(f"instance WireCodec_{name}: WireCodec {name}")
    lines.append("  wire-encode ver msg = encode ver msg")
    lines.append("  wire-decode ver buf = decode ver buf")
    lines.append("")
    lines[imports_at:imports_at] = message_imports(lines[imports_at:])

    return "\n".join(lines)


def generate_api_registry(schemas: list[dict]) -> str:
    """Emit kafka/protocol/api-versions with metadata for every Kafka API key."""
    reqs = {}
    for s in schemas:
        if s.get("type") == "request" and s.get("apiKey") is not None:
            reqs[int(s["apiKey"])] = s

    lines = []
    lines.append("-- | Static registry of all Apache Kafka protocol API keys and supported version ranges.")
    lines.append("-- Auto-generated from data/kafka-protocol-schemas/*.json.")
    lines.append("")
    lines.extend(REGISTRY_IMPORTS)
    lines.append("")
    lines.append("export ApiKeyInfo (..), all-api-keys, lookup-api-key, key-name")
    lines.append("export key-produce, key-fetch, key-list-offsets, key-metadata")
    lines.append("export key-offset-commit, key-offset-fetch, key-find-coordinator")
    lines.append("export key-join-group, key-heartbeat, key-leave-group, key-sync-group")
    lines.append("export key-describe-groups, key-list-groups, key-sasl-handshake")
    lines.append("export key-api-versions, key-create-topics, key-delete-topics")
    lines.append("export key-delete-records, key-init-producer-id, key-add-partitions-to-txn")
    lines.append("export key-add-offsets-to-txn, key-end-txn, key-txn-offset-commit")
    lines.append("export key-describe-acls, key-create-acls, key-delete-acls")
    lines.append("export key-describe-configs, key-alter-configs, key-sasl-authenticate")
    lines.append("export key-create-partitions, key-delete-groups, key-incremental-alter-configs")
    lines.append("export key-describe-cluster, key-describe-producers")
    lines.append("export key-consumer-group-heartbeat, key-consumer-group-describe")
    lines.append("export key-share-group-heartbeat, key-share-group-describe")
    lines.append("export key-share-fetch, key-share-acknowledge")
    lines.append("")
    lines.append("data ApiKeyInfo = {")
    lines.append("  api-key: I16,")
    lines.append("  name: String,")
    lines.append("  msg-meta: Meta,")
    lines.append("")
    lines.append("}")
    constants = [
        ("key-produce", 0),
        ("key-fetch", 1),
        ("key-list-offsets", 2),
        ("key-metadata", 3),
        ("key-offset-commit", 8),
        ("key-offset-fetch", 9),
        ("key-find-coordinator", 10),
        ("key-join-group", 11),
        ("key-heartbeat", 12),
        ("key-leave-group", 13),
        ("key-sync-group", 14),
        ("key-describe-groups", 15),
        ("key-list-groups", 16),
        ("key-sasl-handshake", 17),
        ("key-api-versions", 18),
        ("key-create-topics", 19),
        ("key-delete-topics", 20),
        ("key-delete-records", 21),
        ("key-init-producer-id", 22),
        ("key-add-partitions-to-txn", 24),
        ("key-add-offsets-to-txn", 25),
        ("key-end-txn", 26),
        ("key-txn-offset-commit", 28),
        ("key-describe-acls", 29),
        ("key-create-acls", 30),
        ("key-delete-acls", 31),
        ("key-describe-configs", 32),
        ("key-alter-configs", 33),
        ("key-sasl-authenticate", 36),
        ("key-create-partitions", 37),
        ("key-delete-groups", 42),
        ("key-incremental-alter-configs", 44),
        ("key-describe-cluster", 60),
        ("key-describe-producers", 61),
        ("key-consumer-group-heartbeat", 68),
        ("key-consumer-group-describe", 69),
        ("key-share-group-heartbeat", 76),
        ("key-share-group-describe", 77),
        ("key-share-fetch", 78),
        ("key-share-acknowledge", 79),
    ]
    for cname, cval in constants:
        lines.append(f"{cname}: I16")
        lines.append(f"{cname} = {cval}")
        lines.append("")

    lines.append("all-api-keys: list/List ApiKeyInfo")
    lines.append("all-api-keys = [")
    sorted_keys = sorted(reqs.keys())
    for i, k in enumerate(sorted_keys):
        s = reqs[k]
        sname = s["name"].replace("Request", "")
        vb = version_bounds(s.get("validVersions", "none"))
        min_v = vb[0] if vb else -1
        max_v = vb[1] if vb else -1
        fv = parse_flexible_threshold(s.get("flexibleVersions", "none"))
        fv_s = f"Some {fv}" if fv is not None else "None"
        comma = "," if i + 1 < len(sorted_keys) else ""
        lines.append(
            f'  ApiKeyInfo {{ api-key = {k}, name = "{sname}", '
            f'msg-meta = Meta {{ api-key = {k}, min-version = {min_v}, max-version = {max_v}, flexible-version = {fv_s} }} }}{comma}'
        )
    lines.append("]")
    lines.append("")
    lines.append("lookup-api-key-in: I16 -> list/List ApiKeyInfo -> Option ApiKeyInfo")
    lines.append("lookup-api-key-in key xs = case xs of")
    lines.append("  list/Nil -> None")
    lines.append("  list/Cons info rest -> if eq-i16 info.api-key key then Some info else lookup-api-key-in key rest")
    lines.append("")
    lines.append("lookup-api-key: I16 -> Option ApiKeyInfo")
    lines.append("lookup-api-key key = lookup-api-key-in key all-api-keys")
    lines.append("")
    lines.append("key-name: I16 -> String")
    lines.append("key-name key = case lookup-api-key key of")
    lines.append('  None -> "Unknown"')
    lines.append("  Some info -> info.name")
    lines.append("")
    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser()
    root = Path(__file__).resolve().parents[1]
    parser.add_argument("--schemas", type=Path, default=root / "data" / "kafka-protocol-schemas")
    parser.add_argument("--out-dir", type=Path, default=root / "kafka" / "protocol" / "generated")
    parser.add_argument("--api-versions-out", type=Path, default=root / "kafka" / "protocol" / "api-versions.cinch")
    args = parser.parse_args()

    args.out_dir.mkdir(parents=True, exist_ok=True)
    schema_files = sorted(glob.glob(str(args.schemas / "*.json")))
    schemas = []
    struct_counts: dict[str, int] = {}
    for sf in schema_files:
        with open(sf, "r", encoding="utf-8") as fh:
            data = json.loads(strip_json_comments(fh.read()))
        schemas.append(data)
        top_name = to_type_name(data["name"])
        struct_counts[top_name] = struct_counts.get(top_name, 0) + 1
        for sname, _ in collect_structs(data):
            struct_counts[sname] = struct_counts.get(sname, 0) + 1

    colliding = {k for k, v in struct_counts.items() if v > 1}
    for data in schemas:
        name = to_type_name(data["name"])
        out_path = args.out_dir / f"{module_file_name(name)}.cinch"
        out_path.write_text(generate_module(data, colliding), encoding="utf-8")

    args.api_versions_out.write_text(generate_api_registry(schemas), encoding="utf-8")
    print(f"Generated {len(schemas)} Kafka protocol modules ({len(colliding)} colliding structs disambiguated) into {args.out_dir}")
    print(f"Generated API registry into {args.api_versions_out}")


if __name__ == "__main__":
    main()
