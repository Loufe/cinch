# Declarative syntax islands

A syntax declaration gives a name to a grammar. The compiler expands invocations before ordinary parsing. Generated expressions are subject to the same name resolution, typing, effect and ownership checks as handwritten code.

```cinch
syntax plus where
  entry root
  rule root = n:host "}"
    => "(${n} + 1)"

main: Int
main = plus!{{41}}
```

The outer braces mark the island. The inner braces enclose an ordinary Cinch expression matched by `host`. The start rule consumes the closing brace of the island. The result here is 42.

## Importing a grammar

Place these declarations in `tags.cinch`.

```cinch
syntax tag where
  entry root
  rule root = "<" name:(quote (/[a-z]+/ raw)) ">" body:host "</" close:(quote (/[a-z]+/ raw)) ">" "}"
    where equal name close
    => "(${body})"

syntax number where
  entry root
  rule root = n:/[0-9]+/ "}"
    => "${n}"
```

Select individual grammars with an optional alias. Aliases are local to the importing module.

```cinch
import syntax tags (tag as wrap, number)

main: Int
main = wrap!{
  <value>{number!{40} + 2}</value>
}
```

The shorthand `import syntax tags as tag` picks the grammar with that name or the sole grammar in a module. A missing grammar, duplicate alias or failed equality constraint is an expansion error. A module with `#[no-macros]` refuses a syntax import. Standalone v1 descriptors can still be imported with `import syntax "path/to/grammar.syntax.json" as example`.

A declaration can include a `helpers` block between the entry and the rules. A line such as `text = Html/html-text` gives the template placeholder `${@text}` the spelling `Html/html-text`. The caller needs an ordinary import that supplies that name. See the [web template declarations](../packages/web/src/web/html.cinch).

## Pattern grammar

| Pattern | Meaning |
| --- | --- |
| `"lit"` | Matches the exact literal token `lit` (skipping leading whitespace unless inside a `raw` regex). |
| `/regex/ [raw] [label "..."]` | Matches a regular expression at the current position. `raw` suppresses automatic leading-whitespace skipping (important for text runs and tag names). `label "..."` customizes parse error messages. |
| `<rule>` | Invokes another named rule in the same `syntax` block. |
| `<cap>:<atom>` | Binds the result of matching `<atom>` to capture name `<cap>` for use in `where` constraints and `=>` templates. |
| `host` | Matches a brace-delimited host Cinch expression `{ expr }` (respecting nested braces, strings, and comments) and captures the inner Cinch source. |
| `p1 p2 ...` | Matches a sequence of items in order. |
| `p1 \| p2` | Ordered choice (PEG-style: tries `p1`, then `p2` if `p1` fails). |
| `(p)` | Parenthesized grouping for choices or sequences. |
| `(many <atom> [min N] [sep "..."] [join "..."] [as list])` | Matches zero or more (or at least `N` with `min N`) occurrences of `<atom>`, optionally separated by literal `sep`, joining their rendered outputs with `join` (or emitting a Cinch list with `as list`). |
| `(quote <atom> [strip] [decode html])` | Matches `<atom>` and wraps the matched text as a Cinch string literal. `strip` removes surrounding quotes (`"..."` / `'...'`); `decode html` decodes HTML entities (`&amp;`, `&lt;`, `&#x...;`, etc.). |

## Static `where` constraints

A rule may attach one or more `where` clauses before `=>` to check constraints during expansion.

| Constraint | Meaning |
| --- | --- |
| `where equal <a> <b> ["msg"]` | Requires captures `a` and `b` to match (for example, opening and closing HTML tag names `<p>...</p>`). Fails compilation at the island site if they differ. |
| `where distinct <cap> ["msg"]` | Requires all captured items in a repeated capture `<cap>` to be distinct (for example, duplicate attribute or state names). |
| `where members <cap> <set> ["msg"]` | Requires every captured value in `<cap>` to belong to the captured set `<set>` (for example, checking that every transition target names a declared state). |

## Expansion and diagnostics

A template substitutes the expanded capture for `${name}` and the qualified helper for `${@key}`. An invocation can span multiple lines. The expander pads its output so later source lines retain their numbers. A nested island can appear inside a host expression.

Ordinary raw islands are still available when a name has no declarative grammar. The [syntax tests](../seed/tests/cinch/syntax_islands) and [raw island tests](../seed/tests/cinch/syntax_island_mask) show both paths.
