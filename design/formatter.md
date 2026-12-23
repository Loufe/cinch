# Cinch Conventional Formatter (`cinch fmt`)

**Status:** Active Design & Implementation Specification (companion to [`cli-hierarchy.md`](cli-hierarchy.md) and [`lint-and-deslop.md`](lint-and-deslop.md)).

---

## 1. Design Principles

1. **Strictly Zero-Config (`gofmt` / `ormolu` discipline):** Zero style configuration knobs in `package.toml` or CLI flags. Every Cinch file formats to one canonical **Draft 0.3** style: 2-space indentation, 100-column soft width, sorted contiguous import blocks, opening-newline multiline sensitivity with trailing commas, and zero vertical column-padding alignment.
2. **Step-1 Only & AST-Preserving:** Depends exclusively on `text/lex`, `cinch/parse`, `cinch/exactprint` (`ConcreteFile` + `TriviaMap`), and `text/pretty` (Wadler-Lindig `Doc` → `data/string/Builder`). Never requires typechecking, runs in milliseconds per file even on partially broken workspaces, and leaves AST-transforming simplifications to `cinch fix`.
3. **Zero-Trust Lexical-Tightness & AST Roundtrip Gate (`E-FMT-AST-DRIFT`):** Because Draft 0.3 distinguishes tight `x: T` vs. spaced `x : xs`, tight `list/map` vs. spaced `a / b`, tight `foo-bar` vs. spaced `a - b`, tight `r.x` vs. spaced `.x`, and indentation-driven virtual `{ ; }` layout tokens, `cinch fmt` **re-lexes and re-parses** its output in memory before writing. Any span-erased AST drift or dropped comment aborts with `E-FMT-AST-DRIFT` without touching disk.
4. **Shared Stack with `cinch fix` and `Cinch.Lsp`:** `cinch/fmt/fragment` formats rewritten AST subtrees at their target anchor column for `cinch fix` and `Cinch.Lsp` (`textDocument/formatting`, `textDocument/rangeFormatting`, and virtual `[expand]` buffers).

---

## 2. Canonical Layout Rules (Pure Draft 0.3)

- **File Header:** `#![...]` inner module attributes at col 1 → blank line → contiguous `import` paragraphs sorted alphabetically by module path (with member lists `(Type (..), a, b)` sorted types-then-operators-then-values) → blank line → `export` declarations → top-level declarations separated by 1 blank line (preserving 2 blank lines before `-- ---` section banners).
- **Opening-Newline Rule (`{ ... }`, `[ ... ]`, `( ... )`, `import (...)`):** Keep single-line when width `<= 100` and no newline immediately follows the opening delimiter; format multiline at `+2` spaces with trailing commas when width `> 100` or the author placed a newline after the opening delimiter.
- **Data Declarations:** Records use `data Name = {` with `+2` indented `field: Type,` lines and `}` at col 1; sum types place leading `| Variant ...` at `+2` spaces (except short `<= 60`-col single-line nullary enums).
- **Type Signatures & Equations:** Tight `name: Type`; wrap long signatures after `:` at `+2` spaces breaking before `=>` and `->`. Keep hanging block openers (`= do`, `= case scrut of`, `= {`) on the `=` line so bodies indent once (`+2`), not twice (`+4`).
- **Pipelines & `let` Blocks:** Wrap `|>` chains with leading `|>` at `+2` spaces; format multi-binding `let` blocks vertically (`let\n  x = ...\n  y = ...\nin body`) without brittle `=` padding.
- **Verbatim Escape Hatch:** `#[fmt-skip]` on a declaration or `-- cinch-fmt: off` … `-- cinch-fmt: on` copies raw source bytes verbatim for hand-aligned lookup/SIMD tables.

---

## 3. CLI Modes

- `cinch fmt [paths...]` — format files/directories in-place (respecting `.gitignore`, skipping `build/` and `seed/target/`).
- `cinch fmt --check [paths...]` — CI gate: exit `1` and print unified diff if any file differs from canonical output.
- `cinch fmt --diff [<base>..<head>]` — format only files/ranges modified in the current `jj`/`git` diff.
- `cinch fmt --stdin [--assume-filename <path.cinch>]` — read source from `stdin` and write formatted UTF-8 to `stdout`.
