#!/usr/bin/env python3
"""Derive the qualified-name rename manifest for first-party Cinch packages.

This tool implements section 4 of the Cinch qualified-name overhaul plan.
It scans every .cinch file under packages/ (except the generated
kafka-protocol modules, whose generator owns their names), parses
declaration headers and export lists with a comment/string-aware masker
and a line-oriented parser, derives deterministic candidate renames, applies
the collision fallback rules and pinned exceptions, and writes or checks
tooling/codemod/renames.json.

Deterministic choices documented in code:

* Module paths are relative to the nearest package.toml ancestor, stripping
  a leading src/ when that manifest lists src/ module paths. Category path
  segments are excluded from tags as listed in the plan.
* Kebab tags come from module path segments and declared type/class/type
  family names (kebab spelling, CamelCase words, 2-4 word initials, and the
  first three letters of a one-word name of length >= 3).
* Pascal tags come from module path segment Pascal spellings and every
  CamelCase token prefix shared by at least two declared type/class names
  with non-empty remainders. Type stripping picks the longest matching tag
  including the full name; a full-name match or a digit/lowercase remainder
  leaves the name unchanged (so BigDecimal, Uuid, Url, Http10 stay).
* Value conversion rules run before stripping rules. Leading/trailing tag
  matches pick the longest matching tag sequence, and embedded single-token
  tag removal picks the leftmost interior occurrence. Protected suffixes are
  never removed as trailing tags (the conversion rule still maps e.g.
  string-to-bytes to to-bytes, as pinned by the plan).
* Constructor matching uses the longest matching allowed Pascal prefix
  (including a complete match, so same-named constructors are unchanged);
  owner type words, strict prefixes of those words (>= 2 letters), owner
  initials and their >= 2 letter prefixes (raw and initial-capital forms),
  the full owner name, and module Pascal tags are allowed.
* Collision fallback retries a colliding group with only module-path tags
  when every member changed and the retried names are pairwise distinct and
  do not collide with a member outside the group; otherwise every member is
  left unchanged and reported as an unchanged collision.
* Field renames are grouped per owner type, and final field destinations are
  checked globally for one consistent destination per field spelling.
* Explicit suffix/abbreviation operations from section 4 are emitted first
  and override generic derivation for the named declarations.

The rules above propose names for a tree that still has the old ones, so
--emit and --check only make sense there. renames.json is the reviewed result.
Review kept more of a name than the rules do:

* A name drops only words its module path already says, or a fixed
  abbreviation of them (vk, gl, pg, h1, h2, h3, ws). VkCommandPool becomes
  CommandPool, not Pool.
* A family that shares a prefix drops it together or keeps it, and a type's
  constructors do the same.
* No name takes a built-in one (None, Ok, Result), and none loses a word that
  carries meaning (non-zero-f64, anti-replay-rejects).

--verify checks a renamed tree against the manifest: no module may export or
declare an old name that the manifest gave a new one.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from collections import defaultdict
from dataclasses import dataclass, field
from pathlib import Path
from typing import Dict, List, Optional, Set, Tuple


CATEGORY_WORDS = {
    "data",
    "text",
    "effect",
    "net",
    "crypto",
    "image",
    "store",
    "stream",
    "engine",
    "consensus",
    "prim",
    "function",
    "algebra",
    "category",
    "relation",
    "postgres",
    "terminal-ui",
}

RESERVED_KEYWORDS = {
    "as", "in", "if", "of", "do", "let", "law", "own", "try",
    "data", "type", "then", "else", "case", "with", "prim", "spec",
    "meta", "fact", "where", "Sigma", "proof", "corec", "infix",
    "ccall", "catch", "module", "codata", "effect", "import", "opaque",
    "forall", "letrec", "handle", "export", "infixl", "infixr",
    "erased", "return", "resume", "foreign", "instance", "signature",
    "component",
    # Not reserved by the lexer, but a declaration cannot start with them.
    "resolve", "record", "when", "refines", "contract", "snapshot", "prop",
    "refine", "macro", "stage", "rewrite", "upgrade", "using", "generate",
    "handler", "target",
}

# Type names the compiler owns for staging (`stage-type-name` in
# compiler/cinch/resolve/scope.cinch). A declaration may not take one.
STAGING_TYPES = {
    "Code", "Syntax", "SyntaxBinding", "TypeSyntax", "PackedCode",
    "Declarations", "Name",
    # Refused by the seed compiler, which gives them their own meaning.
    "Type", "Task", "Rule", "Query",
}

# Type names the language provides in every module. They resolve before any
# declaration, so nothing may take one.
PRIMITIVE_TYPES = {
    "Int", "Nat", "Bool", "Unit", "String", "Char", "Bytes", "Symbol", "Array",
    "Isize", "Usize", "I8", "I16", "I32", "I64", "I128",
    "U8", "U16", "U32", "U64", "U128", "F32", "F64",
}

PROTECTED_SUFFIXES = {
    "str",
    "nat",
    "u64",
    "i64",
    "u8",
    "u32",
    "i32",
    "i8",
    "i16",
    "u16",
    "f32",
    "f64",
    "bytes",
    "io",
    "raw",
    "dma",
    "checked",
    "wrapping",
    "saturating",
    "bounded",
    "exact",
    "strict",
    "lenient",
    "lossy",
    "or",
    "n",
}

TEXT_SWEEP = {
    "globs": [
        "seed/tests/**/*.rs",
        "tooling/**/*.py",
        "design/**/*.json",
        "design/**/*.md",
    ],
    "kebab_identifiers": True,
    "qualified_paths": True,
}

PINNED_EXCEPTIONS = {
    ("data/list", "list-length"): "length-nat",
    ("data/string", "string-utf8-at"): "char-at-width",
}

# Explicit section 4 suffix/abbreviation table, in plan order.
SPECIAL_OPS: List[Tuple[str, str, Optional[str], str, str]] = [
    ("category/traversable", "value", None, "sequence-a", "sequence"),
    ("category/traversable", "value", None, "map-m", "traverse"),
    ("category/traversable", "value", None, "for-m", "for"),
    ("category/applicative", "value", None, "replicate-m", "replicate"),
    ("data/list", "value", None, "fold-m", "foldl-monadic"),
    ("text/parse", "value", None, "attempt-p", "attempt"),
    ("text/parse", "value", None, "choice-p", "choice"),
    ("text/parse", "value", None, "label-p", "label"),
    ("text/parse", "value", None, "token-p", "token"),
    ("text/parse", "value", None, "fail-p", "fail"),
    ("text/parse", "value", None, "look-ahead-p", "look-ahead"),
    ("text/parse", "value", None, "not-followed-by-p", "not-followed-by"),
    ("text/parse", "value", None, "many-p", "many"),
    ("text/parse", "value", None, "some-p", "some"),
    ("text/parse", "value", None, "sep-by-p", "sep-by"),
    ("text/parse", "value", None, "sep-by1-p", "sep-by1"),
    ("text/parse", "value", None, "optional-p", "optional"),
    ("text/parse", "value", None, "between-p", "between"),
    ("text/parse", "value", None, "spanned-p", "spanned"),
    ("text/parse", "value", None, "with-recovery-p", "with-recovery"),
    ("text/parse", "value", None, "parse-pure", "pure"),
    ("text/parse", "value", None, "parse-bind", "bind"),
    ("text/parse", "value", None, "parse-fmap", "fmap"),
    ("text/json", "value", None, "attempt-p", "attempt"),
    ("text/json", "value", None, "choice-p", "choice"),
    ("text/json", "value", None, "label-p", "label"),
    ("text/json", "value", None, "fail-p", "fail"),
    ("text/json", "value", None, "look-ahead-p", "look-ahead"),
    ("text/json", "value", None, "many-p", "many"),
    ("text/json", "value", None, "some-p", "some"),
    ("text/json", "value", None, "sep-by-p", "sep-by"),
    ("text/json", "value", None, "sep-by1-p", "sep-by1"),
    ("text/json", "value", None, "optional-p", "optional"),
    ("text/json", "value", None, "between-p", "between"),
    ("text/json", "value", None, "parse-pure", "pure"),
    ("text/json", "value", None, "parse-bind", "bind"),
    ("text/json", "value", None, "parse-fmap", "fmap"),
    ("text/json/types", "value", None, "parser-pure", "pure"),
    ("text/json/types", "value", None, "parser-bind", "bind"),
    ("text/json/types", "value", None, "parser-map", "map"),
    ("text/json/types", "value", None, "parser-ap", "ap"),
    ("text/json/types", "value", None, "parser-alt", "alt"),
    ("text/json/types", "value", None, "parser-fail", "fail"),
]

SPECIAL_KEPT = {
    ("text/parse", "parse-fail"),
    ("text/parse", "parse-note"),
    ("text/json", "parse-json"),
}


# ---------------------------------------------------------------------------
# Source masking
# ---------------------------------------------------------------------------


def mask_cinch_source(src: str) -> str:
    """Return src with comments, string/char literal contents, and attributes removed.

    Newlines are preserved so line-oriented parsing still works. Attributes
    are dropped entirely (rather than space-filled) so a declaration preceded
    by an attribute on the same line still starts at column 0.
    """
    out: List[str] = []
    i = 0
    n = len(src)

    def at_line_start_nonempty() -> bool:
        for ch in reversed(out):
            if ch == "\n":
                return True
            if not ch.isspace():
                return False
        return True

    while i < n:
        c = src[i]
        if src.startswith("--", i):
            j = src.find("\n", i)
            if j < 0:
                j = n
            out.extend(" " * (j - i))
            i = j
            continue
        if src.startswith("{-", i):
            depth = 1
            j = i + 2
            while j < n and depth:
                if src.startswith("{-", j):
                    depth += 1
                    out.extend("  ")
                    j += 2
                elif src.startswith("-}", j):
                    depth -= 1
                    out.extend("  ")
                    j += 2
                else:
                    out.append("\n" if src[j] == "\n" else " ")
                    j += 1
            i = j
            continue
        if c == '"':
            out.append(" ")
            j = i + 1
            while j < n:
                if src[j] == "\\":
                    out.extend("  ")
                    j += 2
                    if j > n:
                        j = n
                    continue
                if src[j] == '"':
                    out.append(" ")
                    j += 1
                    break
                out.append("\n" if src[j] == "\n" else " ")
                j += 1
            i = j
            continue
        if c == "'":
            m = re.match(r"'(?:\\[^\n']*|[^'\\\n])'", src[i:])
            if m:
                out.extend(" " * len(m.group(0)))
                i += len(m.group(0))
                continue
        if src.startswith("#[", i):
            started_at_line_start = at_line_start_nonempty()
            depth = 1
            j = i + 2
            while j < n and depth:
                if src.startswith("--", j):
                    k = src.find("\n", j)
                    if k < 0:
                        k = n
                    j = k
                    continue
                if src.startswith("{-", j):
                    d2 = 1
                    j += 2
                    while j < n and d2:
                        if src.startswith("{-", j):
                            d2 += 1
                            j += 2
                        elif src.startswith("-}", j):
                            d2 -= 1
                            j += 2
                        else:
                            j += 1
                    continue
                if src[j] == '"':
                    j += 1
                    while j < n:
                        if src[j] == "\\":
                            j += 2
                        elif src[j] == '"':
                            j += 1
                            break
                        else:
                            j += 1
                    continue
                if src[j] == "[":
                    depth += 1
                    j += 1
                    continue
                if src[j] == "]":
                    depth -= 1
                    j += 1
                    continue
                if src[j] == "\n":
                    out.append("\n")
                j += 1
            if started_at_line_start:
                while j < n and src[j] in " \t":
                    j += 1
            i = j
            continue
        out.append(c)
        i += 1
    return "".join(out)


# ---------------------------------------------------------------------------
# Lexical helpers
# ---------------------------------------------------------------------------


def camel_words(name: str) -> List[str]:
    s = re.sub(r"([a-z0-9])([A-Z])", r"\1-\2", name)
    s = re.sub(r"([A-Z]+)([A-Z][a-z])", r"\1-\2", s)
    return [w for w in s.split("-") if w]


def kebab_of_pascal(name: str) -> str:
    return "-".join(w.lower() for w in camel_words(name))


def pascal_of_kebab(seg: str) -> str:
    return "".join(p[:1].upper() + p[1:] for p in seg.split("-") if p)


def split_top_level(text: str, seps: Set[str]) -> List[str]:
    parts: List[str] = []
    start = 0
    depth = 0
    for i, c in enumerate(text):
        if c in "([{":
            depth += 1
        elif c in ")]}":
            depth = max(0, depth - 1)
        elif depth == 0 and c in seps:
            parts.append(text[start:i])
            start = i + 1
    parts.append(text[start:])
    return parts


def find_top_level_char(text: str, target: str, start: int = 0) -> int:
    depth = 0
    for i in range(start, len(text)):
        c = text[i]
        if c in "([{":
            depth += 1
        elif c in ")]}":
            depth = max(0, depth - 1)
        elif depth == 0 and c == target:
            return i
    return -1


def matching_brace(text: str, open_pos: int) -> int:
    depth = 0
    for i in range(open_pos, len(text)):
        c = text[i]
        if c == "{":
            depth += 1
        elif c == "}":
            depth -= 1
            if depth == 0:
                return i
    return -1


def first_identifier(text: str, upper_only: bool = False) -> Optional[str]:
    pattern = r"[A-Z][A-Za-z0-9_']*" if upper_only else r"[A-Za-z_][A-Za-z0-9_'-]*"
    m = re.match(r"\s*" + pattern, text)
    return m.group(0) if m else None


def value_name_pattern() -> re.Pattern:
    return re.compile(r"^([a-z][A-Za-z0-9_'-]*!?)")


def has_keyword(line: str, kw: str) -> bool:
    if not line.startswith(kw):
        return False
    if len(line) == len(kw):
        return True
    return line[len(kw)] in " \t"


# ---------------------------------------------------------------------------
# Data model
# ---------------------------------------------------------------------------


@dataclass
class TypeDecl:
    name: str
    kind: str  # type | class | effect
    decl_kind: str  # data | record | class | signature | type | type_family | open_data | effect
    constructors: List[str] = field(default_factory=list)
    fields: List[str] = field(default_factory=list)
    exported_type: bool = False
    exported_ctors: Set[str] = field(default_factory=set)
    exported_fields: Set[str] = field(default_factory=set)


@dataclass
class ValueDecl:
    name: str
    exported: bool = False
    decl_kind: str = "value"


@dataclass
class Module:
    path: Path
    module_name: str
    rel_path: str
    source: str
    masked: str
    lines: List[str]
    line_starts: List[int]
    has_export_list: bool = False
    export_module_items: List[str] = field(default_factory=list)
    export_items: List[Tuple[str, bool]] = field(default_factory=list)
    types: Dict[str, TypeDecl] = field(default_factory=dict)
    type_order: List[str] = field(default_factory=list)
    values: Dict[str, ValueDecl] = field(default_factory=dict)
    value_order: List[str] = field(default_factory=list)
    constructors: Dict[str, str] = field(default_factory=dict)  # ctor -> owner
    constructor_order: List[str] = field(default_factory=list)
    effect_names: List[str] = field(default_factory=list)
    import_aliases: Set[str] = field(default_factory=set)

    def add_value(self, name: str, decl_kind: str = "value") -> None:
        if name not in self.values:
            self.values[name] = ValueDecl(name=name, decl_kind=decl_kind)
            self.value_order.append(name)

    def add_type(self, name: str, kind: str, decl_kind: str) -> TypeDecl:
        if name in self.types:
            return self.types[name]
        td = TypeDecl(name=name, kind=kind, decl_kind=decl_kind)
        self.types[name] = td
        self.type_order.append(name)
        return td

    def add_constructor(self, owner: str, ctor: str) -> None:
        td = self.types.get(owner)
        if td is None:
            td = self.add_type(owner, "type", "open_data")
        if ctor not in self.constructors:
            self.constructors[ctor] = owner
            self.constructor_order.append(ctor)
        if ctor not in td.constructors:
            td.constructors.append(ctor)


# ---------------------------------------------------------------------------
# Package / module paths
# ---------------------------------------------------------------------------


def find_package_root(path: Path) -> Path:
    d = path.parent
    while True:
        if (d / "package.toml").is_file():
            return d
        if d == d.parent:
            return path.parent
        d = d.parent


_manifest_cache: Dict[Path, bool] = {}


def manifest_uses_src(root: Path) -> bool:
    if root in _manifest_cache:
        return _manifest_cache[root]
    p = root / "package.toml"
    uses = False
    if p.is_file():
        try:
            uses = bool(re.search(r'path\s*=\s*["\']src/', p.read_text(errors="replace")))
        except OSError:
            uses = False
    _manifest_cache[root] = uses
    return uses


def module_info_for_path(path: Path) -> Tuple[str, str, Path]:
    root = find_package_root(path)
    rel = path.relative_to(root).as_posix()
    if manifest_uses_src(root) and rel.startswith("src/"):
        rel = rel[4:]
    if rel.endswith(".cinch"):
        rel = rel[: -len(".cinch")]
    return rel, rel, root


# ---------------------------------------------------------------------------
# Parser
# ---------------------------------------------------------------------------


def indented_block_end(lines: List[str], i: int) -> int:
    j = i + 1
    while j < len(lines):
        l = lines[j]
        if l.strip() == "" or l[0].isspace():
            j += 1
            continue
        break
    return j


def parse_fields_body(body: str) -> List[str]:
    fields: List[str] = []
    for seg in split_top_level(body, {",", ";"}):
        seg = seg.strip()
        if not seg or seg.startswith(".."):
            continue
        m = re.match(
            r"^(?:erased\s+)?([A-Za-z_][A-Za-z0-9_'-]*!?)\s*::?\s*",
            seg,
        )
        if m:
            name = m.group(1)
            if name not in fields:
                fields.append(name)
    return fields


def extract_inline_constructors(text: str) -> List[str]:
    text = re.split(r"\bderiving\b", text, maxsplit=1)[0]
    ctors: List[str] = []
    for seg in split_top_level(text, {"|"}):
        seg = seg.strip()
        if seg.startswith("="):
            seg = seg[1:].strip()
        if not seg:
            continue
        m = re.match(r"([A-Z][A-Za-z0-9_']*)", seg)
        if m and m.group(1) not in ctors:
            ctors.append(m.group(1))
    return ctors


def extract_pipe_line_constructor(line: str) -> Optional[str]:
    m = re.match(r"\s*\|\s*([A-Z][A-Za-z0-9_']*)", line)
    return m.group(1) if m else None


def parse_export_lines(lines: List[str], i: int) -> Tuple[List[str], int]:
    """Parse one export statement, joining comma/paren continuations."""
    parts: List[str] = []
    first = lines[i]
    m = re.match(r"^export\b(.*)$", first)
    assert m is not None
    parts.append(m.group(1))
    j = i + 1
    depth = 0
    while True:
        joined = " ".join(parts)
        depth = 0
        for c in joined:
            if c in "([{":
                depth += 1
            elif c in ")]}":
                depth = max(0, depth - 1)
        cur = parts[-1].rstrip()
        if (cur.endswith(",") or depth > 0) and j < len(lines):
            parts.append(lines[j].strip())
            j += 1
            continue
        break
    return parts, j


def parse_module(path: Path) -> Module:
    src = path.read_text(errors="replace")
    masked = mask_cinch_source(src)
    lines = masked.split("\n")
    line_starts: List[int] = []
    pos = 0
    for l in lines:
        line_starts.append(pos)
        pos += len(l) + 1
    rel, module_name, _root = module_info_for_path(path)
    mod = Module(
        path=path,
        module_name=module_name,
        rel_path=rel,
        source=src,
        masked=masked,
        lines=lines,
        line_starts=line_starts,
    )

    pending_extends: List[Tuple[str, List[str]]] = []

    def add_methods_from_block(start: int) -> None:
        end = indented_block_end(lines, start)
        for j in range(start + 1, end):
            l = lines[j]
            if not l.strip() or not l[0].isspace():
                continue
            m = re.match(r"^\s+([a-z][A-Za-z0-9_'-]*!?)\s*:", l)
            if m:
                mod.add_value(m.group(1), "method")

    i = 0
    while i < len(lines):
        line = lines[i]
        if not line or line[0].isspace() or line[0] in "}])":
            i += 1
            continue
        first = value_name_pattern().match(line)
        first_word = first.group(1) if first else ""
        is_attr_only = line.lstrip().startswith("#")

        if has_keyword(line, "export"):
            parts, nxt = parse_export_lines(lines, i)
            mod.has_export_list = True
            text = " ".join(parts)
            for item in split_top_level(text, {","}):
                item = item.strip()
                if not item:
                    continue
                mm = re.match(r"^module\s+(\S+)", item)
                if mm:
                    mod.export_module_items.append(mm.group(1))
                    continue
                if item.startswith("("):
                    # operator export
                    continue
                if "/" in item:
                    # qualified re-export of an imported symbol
                    continue
                mfull = re.match(
                    r"^([A-Za-z_][A-Za-z0-9_'-]*!?)\s*\(\s*\.\.\s*\)\s*$", item
                )
                if mfull:
                    mod.export_items.append((mfull.group(1), True))
                    continue
                mname = re.match(r"^([A-Za-z_][A-Za-z0-9_'-]*!?)", item)
                if mname:
                    mod.export_items.append((mname.group(1), False))
            i = nxt
            continue

        if has_keyword(line, "import"):
            # imports may span lines with parenthesized member lists; skip
            # indented continuation lines naturally.
            i += 1
            continue

        if re.match(r"^open\s+data(?:\s|$)", line) or has_keyword(line, "data"):
            if re.match(r"^open\s+data(?:\s|$)", line):
                header = re.sub(r"^open\s+data(?:\s+|$)", "", line.lstrip())
                decl_kind = "open_data"
            else:
                header = line.lstrip()[len("data") :].lstrip()
                decl_kind = "data"
            if header.startswith("family "):
                name = first_identifier(header[len("family ") :], upper_only=False)
                if name:
                    mod.add_type(name, "type", "type_family")
                i += 1
                continue
            if header.startswith("instance "):
                i += 1
                continue
            # optional multiplicity %1
            header_clean = re.sub(r"^%[A-Za-z0-9_]+\s+", "", header)
            name = first_identifier(header_clean, upper_only=False)
            if not name:
                i += 1
                continue
            td = mod.add_type(name, "type", decl_kind)
            eq_pos = find_top_level_char(line, "=")
            if eq_pos >= 0:
                after = line[eq_pos + 1 :].strip()
                if after.startswith("{"):
                    open_abs = line_starts[i] + line.find("{", eq_pos)
                    close_abs = matching_brace(masked, open_abs)
                    if close_abs > open_abs:
                        body = masked[open_abs + 1 : close_abs]
                        for fname in parse_fields_body(body):
                            if fname not in td.fields:
                                td.fields.append(fname)
                else:
                    for ctor in extract_inline_constructors(after):
                        mod.add_constructor(name, ctor)
                    end = indented_block_end(lines, i)
                    for j in range(i + 1, end):
                        ctor = extract_pipe_line_constructor(lines[j])
                        if ctor:
                            mod.add_constructor(name, ctor)
            else:
                # constructor lines may still follow an empty `data Name` header
                end = indented_block_end(lines, i)
                for j in range(i + 1, end):
                    ctor = extract_pipe_line_constructor(lines[j])
                    if ctor:
                        mod.add_constructor(name, ctor)
            i += 1
            continue

        if has_keyword(line, "extend"):
            rest = line.lstrip()[len("extend") :].strip()
            owner = first_identifier(rest, upper_only=False)
            ctors: List[str] = []
            if owner:
                after_owner = rest[len(owner) :].strip()
                if after_owner.startswith("|"):
                    ctors.extend(extract_inline_constructors(after_owner))
                end = indented_block_end(lines, i)
                for j in range(i + 1, end):
                    ctor = extract_pipe_line_constructor(lines[j])
                    if ctor:
                        ctors.append(ctor)
                pending_extends.append((owner, ctors))
            i += 1
            continue

        if has_keyword(line, "record"):
            rest = line.lstrip()[len("record") :].strip()
            name = first_identifier(rest, upper_only=False)
            if name:
                td = mod.add_type(name, "type", "record")
                open_abs = masked.find("{", line_starts[i])
                if open_abs >= 0:
                    close_abs = matching_brace(masked, open_abs)
                    if close_abs > open_abs:
                        body = masked[open_abs + 1 : close_abs]
                        for fname in parse_fields_body(body):
                            if fname not in td.fields:
                                td.fields.append(fname)
            i += 1
            continue

        if has_keyword(line, "signature") or has_keyword(line, "class"):
            decl_kind = "signature" if line.startswith("signature") else "class"
            rest = line.lstrip()[len(decl_kind) :].strip()
            name = first_identifier(rest, upper_only=False)
            if name:
                mod.add_type(name, "class", decl_kind)
                add_methods_from_block(i)
            i += 1
            continue

        if has_keyword(line, "effect"):
            rest = line.lstrip()[len("effect") :].strip()
            name = first_identifier(rest, upper_only=False)
            if name:
                mod.add_type(name, "class", "effect")
                mod.effect_names.append(name)
            add_methods_from_block(i)
            i += 1
            continue

        if has_keyword(line, "type"):
            rest = line.lstrip()[len("type") :].strip()
            if rest.startswith("instance "):
                i += 1
                continue
            if rest.startswith("family "):
                name = first_identifier(rest[len("family ") :], upper_only=False)
                if name:
                    mod.add_type(name, "type", "type_family")
                i += 1
                continue
            name = first_identifier(rest, upper_only=False)
            if name and name not in {"instance", "family"}:
                mod.add_type(name, "type", "type")
            i += 1
            continue

        if has_keyword(line, "instance"):
            i += 1
            continue

        if (
            has_keyword(line, "infix")
            or has_keyword(line, "infixl")
            or has_keyword(line, "infixr")
        ):
            i += 1
            continue

        if has_keyword(line, "prim"):
            rest = line.lstrip()[len("prim") :].strip()
            m = re.match(
                r"^(?:%[A-Za-z0-9_]+\s+)?([a-z][A-Za-z0-9_'-]*!?)\s*(?::|=|\s|$)",
                rest,
            )
            if m:
                mod.add_value(m.group(1), "prim")
            i += 1
            continue

        if has_keyword(line, "foreign"):
            before_colon = line.split(":", 1)[0].strip()
            toks = before_colon.split()
            if toks:
                candidate = toks[-1]
                if re.match(r"^[a-z][A-Za-z0-9_'-]*!?$", candidate):
                    mod.add_value(candidate, "foreign")
            i += 1
            continue

        if has_keyword(line, "meta") or re.match(r"^scoped\s+meta(?:\s|$)", line):
            body = re.sub(r"^(?:scoped\s+)?meta(?:\s+|$)", "", line).strip()
            if body.startswith("rule ") or body.startswith("lint "):
                mrule = re.match(r"^(?:rule|lint)\s+([a-z][A-Za-z0-9_'-]*!?)", body)
                if mrule:
                    mod.add_value(mrule.group(1), "meta-rule")
            elif body.startswith("table "):
                mtable = first_identifier(body[len("table ") :], upper_only=False)
                if mtable:
                    mod.add_type(mtable, "type", "meta_table")
                    open_abs = masked.find("{", line_starts[i])
                    if open_abs >= 0:
                        close_abs = matching_brace(masked, open_abs)
                        if close_abs > open_abs:
                            td = mod.types[mtable]
                            body_fields = masked[open_abs + 1 : close_abs]
                            for fname in parse_fields_body(body_fields):
                                if fname not in td.fields:
                                    td.fields.append(fname)
            elif body.startswith("attr "):
                pass
            else:
                mmeta = re.match(r"^([a-z][A-Za-z0-9_'-]*!?)\s*[:=]", body)
                if mmeta:
                    mod.add_value(mmeta.group(1), "meta")
            i += 1
            continue

        m = value_name_pattern().match(line)
        if m:
            name = m.group(1)
            if name in {
                "import",
                "export",
                "data",
                "record",
                "type",
                "class",
                "signature",
                "effect",
                "instance",
                "prim",
                "foreign",
                "infix",
                "infixl",
                "infixr",
                "open",
                "extend",
                "module",
                "namespace",
                "where",
                "opaque",
                "codata",
                "prop",
                "derive",
                "deriving",
            }:
                i += 1
                continue
            tail = line[m.end() :]
            if tail.lstrip().startswith(":"):
                mod.add_value(name)
            elif "=" in tail:
                mod.add_value(name)
            i += 1
            continue

        i += 1

    for owner, ctors in pending_extends:
        for ctor in ctors:
            mod.add_constructor(owner, ctor)

    finalize_exports(mod)
    return mod


def finalize_exports(mod: Module) -> None:
    if not mod.has_export_list:
        for td in mod.types.values():
            td.exported_type = True
            td.exported_ctors.update(td.constructors)
            td.exported_fields.update(td.fields)
        for v in mod.values.values():
            v.exported = True
        return
    seen_items: Set[Tuple[str, bool]] = set()
    for name, full in mod.export_items:
        if (name, full) in seen_items:
            continue
        seen_items.add((name, full))
        if name in mod.types:
            td = mod.types[name]
            td.exported_type = True
            if full:
                td.exported_ctors.update(td.constructors)
                td.exported_fields.update(td.fields)
        elif name in mod.constructors:
            owner = mod.constructors[name]
            td = mod.types.get(owner)
            if td is not None:
                td.exported_ctors.add(name)
        elif name in mod.values:
            mod.values[name].exported = True


# ---------------------------------------------------------------------------
# Tag derivation and candidates
# ---------------------------------------------------------------------------


def module_path_tags(mod: Module) -> Tuple[Set[Tuple[str, ...]], Set[str], List[str]]:
    parts = mod.rel_path.split("/")
    segments: List[str] = []
    for seg in parts:
        if seg and seg not in CATEGORY_WORDS:
            segments.append(seg)
    kebab_strings: Set[str] = set(segments)
    kebab_tokens: Set[Tuple[str, ...]] = {
        tuple(s.split("-")) for s in kebab_strings if s
    }
    pascal: Set[str] = set()
    for seg in segments:
        pascal.add(pascal_of_kebab(seg))
    return kebab_tokens, pascal, segments


def type_names_for_tags(mod: Module) -> List[str]:
    return list(mod.type_order)


def kebab_tags_for_mod(mod: Module) -> Set[Tuple[str, ...]]:
    path_kebab, _pascal, _segments = module_path_tags(mod)
    tags: Set[Tuple[str, ...]] = set(path_kebab)
    for tname in type_names_for_tags(mod):
        words = camel_words(tname)
        kebab = "-".join(w.lower() for w in words)
        if kebab:
            tags.add(tuple(kebab.split("-")))
        for w in words:
            lw = w.lower()
            if lw:
                tags.add((lw,))
        if 2 <= len(words) <= 4:
            initials = "".join(w[0].lower() for w in words)
            if initials:
                tags.add((initials,))
        if len(words) == 1 and len(tname) >= 3:
            tags.add((tname[:3].lower(),))
    return tags


def shared_pascal_prefixes(mod: Module) -> Set[str]:
    token_lists: List[List[str]] = []
    for tname in mod.type_order:
        toks = camel_words(tname)
        if toks:
            token_lists.append(toks)
    prefixes: Set[str] = set()
    for toks in token_lists:
        for k in range(1, len(toks)):
            prefix_tokens = tuple(toks[:k])
            sharing = [
                t for t in token_lists if len(t) > k and tuple(t[:k]) == prefix_tokens
            ]
            if len(sharing) >= 2:
                prefixes.add("".join(prefix_tokens))
    return prefixes


def pascal_tags_for_mod(mod: Module) -> Tuple[Set[str], Set[str]]:
    _kebab, path_pascal, _segments = module_path_tags(mod)
    all_pascal = set(path_pascal)
    all_pascal.update(shared_pascal_prefixes(mod))
    return all_pascal, set(path_pascal)


def prefix_tag_match(tokens: List[str], tags: Set[Tuple[str, ...]], end_idx: int) -> bool:
    return end_idx >= 1 and tuple(tokens[:end_idx]) in tags


def value_candidate(name: str, tags: Set[Tuple[str, ...]], own: str) -> str:
    """The name without its tag. `own` is the module's last path segment."""
    if not re.match(r"^[a-z][a-z0-9]*(?:-[a-z0-9]+)*!?$", name):
        return name
    if name.startswith("with-"):
        return name
    # preserver trailing bang suffix while tokenizing the kebab part
    bang = name.endswith("!")
    base = name[:-1] if bang else name
    tokens = base.split("-")
    if len(tokens) == 0:
        return name

    def finish(toks: List[str]) -> str:
        s = "-".join(toks)
        return s + ("!" if bang else "")

    # 1. conversions first
    # <t>-to-<X>
    positions = [
        k
        for k in range(1, len(tokens) - 1)
        if tokens[k] == "to" and prefix_tag_match(tokens, tags, k)
    ]
    if positions:
        k = max(positions)
        return finish(["to"] + tokens[k + 1 :])
    positions = [
        k
        for k in range(1, len(tokens) - 1)
        if tokens[k] == "from" and prefix_tag_match(tokens, tags, k)
    ]
    if positions:
        k = max(positions)
        return finish(["from"] + tokens[k + 1 :])
    # <X>-to-<t>
    positions = [
        m
        for m in range(1, len(tokens) - 1)
        if tokens[m] == "to"
        and len(tokens) > m + 1
        and tuple(tokens[m + 1 :]) in tags
    ]
    if positions:
        m = min(positions)
        return finish(["from"] + tokens[:m])
    # <X>-from-<t>
    positions = [
        m
        for m in range(1, len(tokens) - 1)
        if tokens[m] == "from"
        and len(tokens) > m + 1
        and tuple(tokens[m + 1 :]) in tags
    ]
    if positions:
        m = min(positions)
        return finish(["to"] + tokens[:m])

    # 2. longest leading kebab tag sequence, remainder non-empty
    for k in range(len(tokens) - 1, 0, -1):
        if tuple(tokens[:k]) in tags:
            return finish(tokens[k:])

    # 3. the module's own name trailing or embedded (`list/sum-list`). Words
    # of declared type names are not tags here: in `status-bad-request` or
    # `is-finite-f64` they are what the name says.
    if len(tokens) >= 2 and tokens[-1] == own and own not in PROTECTED_SUFFIXES:
        return finish(tokens[:-1])
    for idx in range(1, len(tokens) - 1):
        if tokens[idx] == own:
            return finish(tokens[:idx] + tokens[idx + 1 :])
    return name


def type_candidate(name: str, tags: Set[str]) -> str:
    matches = [t for t in tags if t and name.startswith(t)]
    if not matches:
        return name
    tag = max(matches, key=lambda s: (len(s), s))
    if len(tag) >= len(name):
        return name
    remainder = name[len(tag) :]
    if not remainder[0].isupper():
        return name
    return remainder


def constructor_candidate(
    ctor: str,
    owner: Optional[str],
    module_pascal: Set[str],
    include_owner: bool = True,
) -> str:
    allowed: Set[str] = set(module_pascal)
    if include_owner and owner:
        words = camel_words(owner)
        allowed.add(owner)
        for w in words:
            allowed.add(w)
            for l in range(2, len(w)):
                allowed.add(w[:l])
        if 2 <= len(words) <= 4:
            raw = "".join(w[0] for w in words)
            title = raw[:1].upper() + raw[1:].lower() if raw else ""
            for l in range(2, len(raw) + 1):
                allowed.add(raw[:l])
                allowed.add(title[:l])
    matches = [s for s in allowed if s and ctor.startswith(s)]
    if not matches:
        return ctor
    pref = max(matches, key=lambda s: (len(s), s))
    if len(pref) >= len(ctor):
        return ctor
    remainder = ctor[len(pref) :]
    if not remainder[0].isupper():
        return ctor
    return remainder


def field_candidate(
    fname: str,
    owner: str,
    module_path_kebab: Set[Tuple[str, ...]],
    include_owner: bool = True,
) -> str:
    tokens = fname.split("-")
    if len(tokens) < 2:
        return fname
    p = tokens[0]
    if not p or not any(ch.isalpha() for ch in p):
        return fname
    words = camel_words(owner)
    lower_words = {w.lower() for w in words}
    if p.lower() in lower_words:
        return fname
    matched = False
    if include_owner:
        for w in words:
            lw = w.lower()
            if len(p) < len(lw) and lw.startswith(p.lower()):
                matched = True
                break
        if not matched and 2 <= len(words) <= 4:
            initials = "".join(w[0].lower() for w in words)
            if p.lower() == initials:
                matched = True
    if not matched:
        single_module_tags = {t[0] for t in module_path_kebab if len(t) == 1}
        if p in single_module_tags:
            matched = True
    if matched:
        return "-".join(tokens[1:])
    return fname


# ---------------------------------------------------------------------------
# Audit and collision resolution
# ---------------------------------------------------------------------------


@dataclass
class Member:
    kind: str  # value | type | class | constructor | field
    namespace: str
    name: str
    owner: Optional[str]
    candidate: str
    retry: str
    renameable: bool
    changed: bool
    pinned: bool = False
    retried: bool = False


@dataclass
class AuditResult:
    operations: List[dict]
    unresolved: List[str]
    unchanged_collisions: List[str]
    retry_resolved: List[str]
    pinned_used: List[str]
    counts: Dict[str, int]


def make_op(kind: str, module: str, owner: Optional[str], old: str, new: str) -> dict:
    op = {"op": "rename", "module": module, "kind": kind}
    if owner is not None:
        op["owner"] = owner
    op["from"] = old
    op["to"] = new
    return op


def resolve_group(
    members: List[Member],
    namespace_label: str,
    unchanged_collisions: List[str],
    retry_resolved: List[str],
) -> None:
    # Resolve one module namespace to a fixed point. Rule 2 retries a
    # colliding group once with module-only tags when every member changed
    # and the retried names are pairwise distinct. Rule 3 leaves a still
    # colliding group at its original names. Rescanning after each step
    # catches collisions created by a retry or by a fallback-to-original.
    if not members:
        return
    for m in members:
        if m.renameable and not m.pinned and m.candidate in RESERVED_KEYWORDS:
            unchanged_collisions.append(
                f"{namespace_label}: reserved keyword candidate {m.candidate!r} for {m.name}"
            )
            m.candidate = m.name
            m.changed = False
        if m.retry in RESERVED_KEYWORDS:
            m.retry = m.name
    # A name that moves must not land on a sibling's old spelling, even when
    # that sibling moves too: code written before the rename would then still
    # resolve, to a different declaration.
    originals = {m.name for m in members}
    for m in members:
        if not m.renameable or m.pinned:
            continue
        if m.retry != m.name and m.retry in originals:
            m.retry = m.name
        if m.candidate != m.name and m.candidate in originals:
            unchanged_collisions.append(
                f"{namespace_label}: {m.name} would take over the name {m.candidate}"
            )
            m.candidate = m.retry
            m.changed = m.candidate != m.name
    while True:
        groups: Dict[str, List[Member]] = defaultdict(list)
        for m in members:
            groups[m.candidate].append(m)
        colliding = [
            (cand, grp) for cand, grp in groups.items() if len(grp) > 1
        ]
        if not colliding:
            break
        cand, grp = sorted(colliding, key=lambda x: x[0])[0]
        if all(
            m.renameable and m.candidate != m.name and not m.retried
            for m in grp
        ):
            new_names = [m.retry for m in grp]
            if len(set(new_names)) == len(new_names):
                for m in grp:
                    m.candidate = m.retry
                    m.retried = True
                    m.changed = m.candidate != m.name
                continue
        # rule 3: leave every member unchanged
        before = [(m.name, m.candidate) for m in grp]
        for m in grp:
            if not m.pinned:
                m.candidate = m.name
                m.changed = False
        unchanged_collisions.append(
            f"{namespace_label} candidate {cand!r}: "
            f"{', '.join(sorted(m.name for m in grp))}"
        )
        if [(m.name, m.candidate) for m in grp] == before:
            # Duplicate original declaration names: leave for the final
            # namespace check to report as unresolved.
            break
    wins = [
        m for m in members
        if m.retried and m.renameable and m.changed and m.candidate == m.retry
    ]
    if wins:
        retry_resolved.append(
            f"{namespace_label}: "
            + ", ".join(f"{m.name} -> {m.candidate}" for m in wins)
        )


def field_owners(modules: List[Module]) -> Dict[str, Set[str]]:
    """Every record that declares each field label, including the generated
    and compiler modules this audit does not rename."""
    repo = Path(__file__).resolve().parents[2]
    seen = {m.path.resolve() for m in modules}
    extra = [
        parse_module(p)
        for root in ("packages", "compiler/cinch")
        for p in sorted((repo / root).rglob("*.cinch"))
        if p.resolve() not in seen
    ]
    owners: Dict[str, Set[str]] = defaultdict(set)
    for mod in list(modules) + extra:
        for tname, td in mod.types.items():
            for fname in td.fields:
                owners[fname].add(f"{mod.module_name}#{tname}")
    return owners


def separate_shared_namespace(
    types: List[Member],
    ctors: List[Member],
    label: str,
    unchanged_collisions: List[str],
    fully_exported: Optional[Set[str]],
) -> None:
    """Types and constructors of a module are bindings in one scope.

    A constructor may share its spelling only with the type that owns it,
    as in `data Key | Key: Bytes -> Key`. When the two already share one,
    the type's rename moves both. Any other shared destination leaves the
    constructor at its original name.
    """
    originals = {t.name for t in types}

    def may_share(ctor: Member, owner: Member) -> bool:
        if owner.name == ctor.name:
            return True
        return owner.name == ctor.owner and (
            fully_exported is None or owner.name in fully_exported or not ctor.renameable
        )

    for c in ctors:
        if c.name in originals and c.changed:
            c.candidate, c.changed = c.name, False
    while True:
        finals = {t.candidate: t for t in types}
        clash = next(
            (c for c in ctors if c.candidate in finals and not may_share(c, finals[c.candidate])),
            None,
        )
        if clash is None:
            return
        other = finals[clash.candidate]
        loser = clash if clash.changed else other
        if not loser.changed:
            return
        unchanged_collisions.append(
            f"{label} types and constructors: {loser.name} -> {loser.candidate!r} is already a name here"
        )
        loser.candidate, loser.changed = loser.name, False


def audit_modules(modules: List[Module]) -> AuditResult:
    unresolved: List[str] = []
    unchanged_collisions: List[str] = []
    retry_resolved: List[str] = []
    pinned_used: List[str] = []
    operations: List[dict] = []

    # Explicit special operations, emitted first in plan order.
    module_by_name = {m.module_name: m for m in modules}
    special_handled: Dict[str, Set[str]] = defaultdict(set)
    special_kept: Dict[str, Set[str]] = defaultdict(set)
    for mod_name, kept_name in SPECIAL_KEPT:
        special_kept[mod_name].add(kept_name)
    for mod_name, kind, owner, old, new in SPECIAL_OPS:
        mod = module_by_name.get(mod_name)
        if mod is None:
            unresolved.append(f"special op module missing: {mod_name}")
            continue
        exists = old in mod.values or old in mod.types or old in mod.constructors
        if not exists:
            unresolved.append(f"special op source missing: {mod_name}:{old}")
            continue
        special_handled[mod_name].add(old)
        operations.append(make_op(kind, mod_name, owner, old, new))

    generic_ops: List[dict] = []
    # Track destinations only for owners actually renamed. A spelling-wide
    # rename in the codemod rewrites every declaration with that spelling,
    # so an unchanged owner is not an ambiguous mapping; two changed owners
    # mapping the same spelling to different new names is the ambiguity.
    field_final: Dict[str, Dict[str, str]] = defaultdict(dict)

    for mod in sorted(modules, key=lambda m: m.module_name):
        mod_name = mod.module_name
        path_kebab, path_pascal, _segments = module_path_tags(mod)
        full_kebab = kebab_tags_for_mod(mod)
        own_name = mod_name.rsplit("/", 1)[-1]
        full_pascal, path_pascal_only = pascal_tags_for_mod(mod)

        # Meta tables and rules are named by facts and lints as data, so
        # their names stay.
        meta_named = set(re.findall(r"(?m)^meta (?:table|rule|lattice|attr|lint|snapshot) ([\w-]+)", mod.masked))

        # `conn: Type` makes `conn` a type variable of the signatures here. A
        # value of that name would capture them.
        type_params = set(re.findall(r"(?m)^\s+([a-z][\w-]*): Type\b", mod.masked))

        # ---- values namespace ----
        value_members: List[Member] = []
        for vname in mod.value_order:
            vd = mod.values[vname]
            if vname in special_handled[mod_name]:
                continue
            if vname in special_kept[mod_name] or vname in meta_named or value_candidate(vname, full_kebab, own_name) in type_params:
                value_members.append(
                    Member("value", "value", vname, None, vname, vname, False, False)
                )
                continue
            if not vd.exported:
                value_members.append(
                    Member("value", "value", vname, None, vname, vname, False, False)
                )
                continue
            pinned_to = PINNED_EXCEPTIONS.get((mod_name, vname))
            if pinned_to is not None:
                cand = pinned_to
                retry = pinned_to
                pinned_used.append(f"{mod_name}: {vname} -> {pinned_to}")
                value_members.append(
                    Member("value", "value", vname, None, cand, retry, True, True, True)
                )
            else:
                cand = value_candidate(vname, full_kebab, own_name)
                retry = value_candidate(vname, path_kebab, own_name)
                value_members.append(
                    Member("value", "value", vname, None, cand, retry, True, cand != vname)
                )
        resolve_group(
            value_members,
            f"{mod_name} values",
            unchanged_collisions,
            retry_resolved,
        )

        # ---- types/classes namespace ----
        type_members: List[Member] = []
        for tname in mod.type_order:
            td = mod.types[tname]
            if not td.exported_type or tname in meta_named:
                type_members.append(
                    Member(td.kind, "type", tname, None, tname, tname, False, False)
                )
                continue
            cand = type_candidate(tname, full_pascal)
            retry = type_candidate(tname, path_pascal_only)
            if cand in PRIMITIVE_TYPES or cand in STAGING_TYPES:
                unchanged_collisions.append(f"{mod_name} types: {tname} would take the built-in name {cand}")
                cand = retry = tname
            type_members.append(
                Member(td.kind, "type", tname, None, cand, retry, True, cand != tname)
            )
        resolve_group(
            type_members,
            f"{mod_name} types",
            unchanged_collisions,
            retry_resolved,
        )

        # ---- constructors namespace ----
        ctor_members: List[Member] = []
        for ctor in mod.constructor_order:
            owner = mod.constructors[ctor]
            td = mod.types.get(owner)
            exported = td is not None and ctor in td.exported_ctors
            if not exported:
                ctor_members.append(
                    Member("constructor", "constructor", ctor, owner, ctor, ctor, False, False)
                )
                continue
            cand = constructor_candidate(ctor, owner, path_pascal_only, include_owner=True)
            retry = constructor_candidate(ctor, owner, path_pascal_only, include_owner=False)
            if cand in PRIMITIVE_TYPES:
                unchanged_collisions.append(f"{mod_name} constructors: {ctor} would hide the primitive {cand}")
                cand = retry = ctor
            ctor_members.append(
                Member("constructor", "constructor", ctor, owner, cand, retry, True, cand != ctor)
            )
        resolve_group(
            ctor_members,
            f"{mod_name} constructors",
            unchanged_collisions,
            retry_resolved,
        )

        # `export T` names the type alone. A constructor that took the same
        # name would be exported only as part of an abstract type.
        full = {name for name, is_full in mod.export_items if is_full} if mod.has_export_list else None
        separate_shared_namespace(type_members, ctor_members, mod_name, unchanged_collisions, full)

        # ---- fields, grouped per owner type ----
        field_members_by_owner: Dict[str, List[Member]] = defaultdict(list)
        for tname in mod.type_order:
            td = mod.types[tname]
            if not td.fields:
                continue
            owner_members: List[Member] = []
            for fname in td.fields:
                exported = fname in td.exported_fields
                if not exported:
                    owner_members.append(
                        Member("field", "field", fname, tname, fname, fname, False, False)
                    )
                    continue
                cand = field_candidate(fname, tname, path_kebab, include_owner=True)
                retry = field_candidate(fname, tname, path_kebab, include_owner=False)
                owner_members.append(
                    Member("field", "field", fname, tname, cand, retry, True, cand != fname)
                )
            resolve_group(
                owner_members,
                f"{mod_name} fields of {tname}",
                unchanged_collisions,
                retry_resolved,
            )
            field_members_by_owner[tname] = owner_members

        # ---- post-resolution namespace uniqueness and operation generation ----
        for namespace_members, namespace_label in (
            (value_members, "values"),
            (type_members, "types"),
            (ctor_members, "constructors"),
        ):
            final_counts: Dict[str, List[Member]] = defaultdict(list)
            for m in namespace_members:
                final_counts[m.candidate].append(m)
            for cand, grp in final_counts.items():
                if len(grp) > 1 and not all(m.pinned for m in grp):
                    unresolved.append(
                        f"{mod_name} {namespace_label}: duplicate final name "
                        f"{cand!r} from {', '.join(sorted(m.name for m in grp))}"
                    )
            for m in namespace_members:
                if m.renameable and m.changed and m.candidate != m.name:
                    generic_ops.append(make_op(m.kind, mod_name, m.owner, m.name, m.candidate))

        for tname, owner_members in field_members_by_owner.items():
            final_counts: Dict[str, List[Member]] = defaultdict(list)
            for m in owner_members:
                final_counts[m.candidate].append(m)
            for cand, grp in final_counts.items():
                if len(grp) > 1:
                    unresolved.append(
                        f"{mod_name} fields of {tname}: duplicate final name "
                        f"{cand!r} from {', '.join(sorted(m.name for m in grp))}"
                    )
            for m in owner_members:
                if m.renameable and m.changed and m.candidate != m.name:
                    field_final[m.name][f"{mod_name}#{tname}"] = m.candidate
                    generic_ops.append(make_op("field", mod_name, m.owner, m.name, m.candidate))

    # A label is rewritten by spelling, so it moves only when every type that
    # declares it, in packages and in the compiler, moves it too.
    declared_owners = field_owners(modules)
    split = {
        spelling for spelling, dests in field_final.items()
        if declared_owners[spelling] - set(dests)
    }
    for spelling in sorted(split):
        others = sorted(declared_owners[spelling] - set(field_final[spelling]))
        unchanged_collisions.append(
            f"field {spelling!r} is also declared by {', '.join(others[:3])}"
        )
        del field_final[spelling]
    generic_ops = [
        o for o in generic_ops if not (o["kind"] == "field" and o["from"] in split)
    ]

    # Field spelling consistency across all renamed owners/modules.
    for spelling, dests in sorted(field_final.items()):
        distinct = sorted(set(dests.values()))
        if len(distinct) > 1:
            unresolved.append(
                f"field spelling {spelling!r} maps to different destinations: "
                + ", ".join(f"{k}->{v}" for k, v in sorted(dests.items()))
            )

    # Pinned exception final target checks are already folded through namespace
    # resolution; any collision there appears as duplicate final names.

    kind_order = {
        "value": 0,
        "type": 1,
        "class": 2,
        "constructor": 3,
        "field": 4,
    }
    # sort generic ops deterministically; preserve special ops first
    generic_ops.sort(
        key=lambda o: (
            o["module"],
            kind_order.get(o["kind"], 9),
            o.get("owner", ""),
            o["from"],
            o["to"],
        )
    )
    all_ops = operations + generic_ops
    counts: Dict[str, int] = defaultdict(int)
    for op in all_ops:
        counts[op["kind"]] += 1
    return AuditResult(
        operations=all_ops,
        unresolved=unresolved,
        unchanged_collisions=unchanged_collisions,
        retry_resolved=retry_resolved,
        pinned_used=pinned_used,
        counts=dict(counts),
    )


# ---------------------------------------------------------------------------
# Discovery and pinned checks
# ---------------------------------------------------------------------------


def discover_modules(repo_root: Path) -> List[Module]:
    packages = repo_root / "packages"
    paths = sorted(packages.rglob("*.cinch"))
    mods: List[Module] = []
    generated_prefix = packages / "kafka-protocol" / "kafka" / "protocol" / "generated"
    for p in paths:
        try:
            p.relative_to(generated_prefix)
            continue
        except ValueError:
            pass
        mods.append(parse_module(p))
    return mods


def check_pinned(result: AuditResult) -> List[str]:
    failures: List[str] = []
    by_key: Dict[Tuple[str, str, Optional[str], str], str] = {}
    for op in result.operations:
        key = (op["module"], op["kind"], op.get("owner"), op["from"])
        by_key[key] = op["to"]

    pinned = [
        ("data/list", "value", None, "list-length", "length-nat"),
        ("data/string", "value", None, "string-utf8-at", "char-at-width"),
        ("text/tar", "type", None, "TarHeader", "Header"),
        ("text/tar", "value", None, "tar-read", "read"),
        ("text/tar", "constructor", "TarError", "TarBadHeader", "BadHeader"),
        ("data/string", "value", None, "string-concat", "concat"),
        ("category/traversable", "value", None, "sequence-a", "sequence"),
        ("category/traversable", "value", None, "map-m", "traverse"),
        ("category/traversable", "value", None, "for-m", "for"),
        ("category/applicative", "value", None, "replicate-m", "replicate"),
        ("data/list", "value", None, "fold-m", "foldl-monadic"),
        ("text/parse", "value", None, "attempt-p", "attempt"),
        ("text/json", "value", None, "parse-json", "__KEEP__"),
        ("text/parse", "value", None, "parse-fail", "__KEEP__"),
        ("text/parse", "value", None, "parse-note", "__KEEP__"),
        ("text/json/types", "value", None, "parser-pure", "pure"),
        ("text/json/types", "value", None, "parser-bind", "bind"),
        ("text/json/types", "value", None, "parser-map", "map"),
        ("text/json/types", "value", None, "parser-ap", "ap"),
        ("text/json/types", "value", None, "parser-alt", "alt"),
        ("text/json/types", "value", None, "parser-fail", "fail"),
    ]
    for mod, kind, owner, old, expected in pinned:
        key = (mod, kind, owner, old)
        actual = by_key.get(key)
        if expected == "__KEEP__":
            if actual is not None:
                failures.append(f"pinned keep failed: {mod}:{old} -> {actual}")
        else:
            if actual != expected:
                failures.append(
                    f"pinned rename failed: {mod}:{old} expected {expected}, got {actual}"
                )
    # Also verify there is no rename operation for parse-fail/note/parse-json
    # under a different kind/owner spelling.
    for mod, old in (
        ("text/parse", "parse-fail"),
        ("text/parse", "parse-note"),
        ("text/json", "parse-json"),
    ):
        for op in result.operations:
            if op.get("module") == mod and op.get("from") == old:
                failures.append(f"pinned keep operation present: {mod}:{old}")
    return failures


def build_manifest(result: AuditResult) -> dict:
    return {
        "version": 1,
        "operations": result.operations,
        "plugins": [],
        "text_sweep": TEXT_SWEEP,
    }


def print_report(result: AuditResult) -> None:
    total = len(result.operations)
    print(f"operations: {total}")
    order = ["value", "type", "class", "constructor", "field"]
    parts = []
    for k in order:
        if result.counts.get(k):
            parts.append(f"{k}={result.counts[k]}")
    for k in sorted(result.counts):
        if k not in order:
            parts.append(f"{k}={result.counts[k]}")
    print("by kind: " + (", ".join(parts) if parts else "none"))
    print(f"pinned exceptions: {len(result.pinned_used)}")
    for line in result.pinned_used:
        print(f"  {line}")
    print(f"retry-resolved collisions: {len(result.retry_resolved)}")
    for line in result.retry_resolved[:40]:
        print(f"  {line}")
    if len(result.retry_resolved) > 40:
        print(f"  ... ({len(result.retry_resolved) - 40} more)")
    print(f"unchanged collisions: {len(result.unchanged_collisions)}")
    for line in result.unchanged_collisions[:120]:
        print(f"  {line}")
    if len(result.unchanged_collisions) > 120:
        print(f"  ... ({len(result.unchanged_collisions) - 120} more)")
    print(f"unresolved collisions: {len(result.unresolved)}")
    for line in result.unresolved:
        print(f"  {line}")


def verify_renamed(modules: List[Module], manifest: dict) -> List[str]:
    """Old names a module still declares, though the manifest renamed them."""
    renamed: Dict[str, Dict[str, str]] = {}
    for op in manifest["operations"]:
        if op["kind"] != "field":
            renamed.setdefault(op["module"], {})[op["from"]] = op["to"]
    by_name = {mod.module_name: mod for mod in modules}
    failures: List[str] = []
    for name, ops in sorted(renamed.items()):
        mod = by_name.get(name)
        if mod is None:
            continue
        fresh = set(ops.values())
        declared = set(mod.values) | set(mod.types) | set(mod.constructors)
        for old in sorted(declared & set(ops)):
            if old not in fresh:
                failures.append(f"{name} still declares `{old}`; it is `{ops[old]}` now")
    return failures


def main(argv: Optional[List[str]] = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--emit", metavar="PATH", help="write renames.json manifest")
    ap.add_argument("--check", action="store_true", help="verify pinned audit invariants")
    ap.add_argument("--verify", action="store_true", help="check a renamed tree against renames.json")
    args = ap.parse_args(argv)

    if not args.emit and not args.check and not args.verify:
        ap.error("one of --emit, --check or --verify is required")

    repo_root = Path(__file__).resolve().parents[2]
    modules = discover_modules(repo_root)
    if args.verify:
        manifest = json.loads((repo_root / "tooling/codemod/renames.json").read_text())
        stale = verify_renamed(modules, manifest)
        for line in stale:
            print(line, file=sys.stderr)
        print(f"{len(manifest['operations'])} renames checked, {len(stale)} old names left")
        return 1 if stale else 0
    result = audit_modules(modules)

    if args.emit:
        out_path = Path(args.emit)
        if not out_path.is_absolute():
            out_path = repo_root / out_path
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(
            json.dumps(build_manifest(result), indent=2, ensure_ascii=False) + "\n"
        )

    print_report(result)

    failures: List[str] = []
    failures.extend(result.unresolved)
    if args.check:
        failures.extend(check_pinned(result))

    if failures:
        print("failures:", file=sys.stderr)
        for f in failures:
            print(f"  {f}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
