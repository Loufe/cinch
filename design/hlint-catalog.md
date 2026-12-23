# Wholesale HLint & Production Haskell Rule Catalog for Cinch

**Status:** Active Design & Implementation Specification (companion to [`lint-and-deslop.md`](lint-and-deslop.md)).

This document maps upstream [`ndmitchell/hlint`](https://github.com/ndmitchell/hlint) (all 21 compiled `src/Hint/*.hs` AST passes and all 28 rule sections in `data/hlint.yaml`) plus production rules from `mercury-web-backend` into Cinch's qualified standard library and strict, effect-typed semantics.

---

## 1. Compiler-Backed Matcher & Soundness Upgrades

### 1.1 Equational Pipeline Normalization & `[lints.style]` Preservation
`meta/lint/match` normalizes applications before matching each declarative `lhs ==> rhs` rule across four surface styles—**emitting the replacement in the author's existing house style** by default (`application_chains = "preserve"`):
1. Direct call: `list/concat (map f xs)` → `concat-map f xs`
2. Low-precedence `$`: `list/concat $ map f xs` → `concat-map f xs`
3. Forward pipeline `|>`: `xs |> map f |> list/concat` → `xs |> concat-map f`
4. Point-free `compose`: `compose list/concat (map f)` → `concat-map f`
5. Resolved `Symbol` identity (`meta/cst-nodes.resolved_sym`): immune to import aliases and local variable shadowing.

House-style preferences live in `package.toml`:
```toml
[lints.style]
application_chains   = "preserve"      # "preserve" | "pipe" | "dollar" | "compose"
point_free           = "lambdas-only"  # "off" | "lambdas-only" | "aggressive"
prefer_explicit_case = true
allow_single_line_do = true
allow_unless         = true
numeric_underscores  = "off"           # "off" | "suggest" | "warn" | "deny"
```

### 1.2 Strict, Effectful (`[E]`), Linear (`%1`), & IEEE-754 `NaN` Guards
- **Subexpression-dropping rules** (`const x y ==> x`, `if c then x else x ==> x`, `fst (x, y) ==> x`, `take 0 xs ==> []`, `case v of _ -> e ==> e`) require `is-pure` and `%many` on dropped terms.
- **Eager-argument rewrites** (`case opt of None -> d; Some x -> x ==> option/from d opt`) require `d` to be a cheap pure atom so non-trivial/effectful fallback branches are never evaluated eagerly.
- **Order-inversion rewrites** (`not (a < b) ==> a >= b`, `if a >= b then a else b ==> foldable/larger a b`) are `SafeAuto` on lawful total `Ord` types (`Int`, `Nat`, `U64`, `String`, `Char`) and downgraded to `Suggested` with an IEEE-754 `NaN` note on `F32` / `F64`.

---

## 2. All 21 Built-In HLint AST Passes (`src/Hint/*.hs`)

| Upstream Pass | Cinch Rule Codes | Policy & Notes |
| --- | --- | --- |
| `Bracket.hs` | `idiom/redundant-parens`, `idiom/redundant-dollar` | `SafeAuto`: `(atom)` → `atom`, `f (atom)` → `f atom`, `if (c) then (t) else (e)`, `[(e)]`, `{ k = (e) }`, `(f x) y` → `f x y`, `f $ atom` → `f atom`. |
| `Fixities.hs` | `idiom/redundant-operator-parens` | `Suggested`: uses Cinch's resolved fixity table while keeping clarity parens around mixed bitwise/comparison expressions. |
| `Negation.hs` | `idiom/ambiguous-unary-negation` | `SafeAuto`: parenthesizes unary `-` adjacent to tighter-binding binary/shift operators. |
| `Lambda.hs` | `idiom/collapse-lambda`, `idiom/eta-reduce`, `idiom/promote-eq-lambda` | `SafeAuto` / `Suggested`: `\x -> \y -> e` → `\x y -> e`; `\x -> f x` → `f` (only when `f` is a pure value/fn ref with no `%1` borrow lifetime shift). |
| `List.hs` | `idiom/cons-onto-list-literal`, `idiom/cons-over-singleton-append`, `idiom/meta-query-guards` | `SafeAuto`: arbitrary-length `x1 : ... : [y1..ym]` → `[x1, ..., y1..ym]`; `[x] <> xs` → `x : xs`; `guard True` / `guard False` in `meta rule` queries. |
| `ListRec.hs` | `idiom/bespoke-list-recursion` | `Suggested`: recognizes self-recursive `[]` / `h : t` functions equivalent to `map`, `filter`, `foldr`, `foldl`, `foldl-monadic`, `any`, `all`, `sum`, `product`, `find`. |
| `Monad.hs` | `idiom/do-redundant-pure`, `idiom/do-use-fmap`, `idiom/do-pure-to-let`, `idiom/do-use-join`, `idiom/do-discarded-traversal`, `idiom/redundant-do` | `SafeAuto`: `do { ...; x <- m; pure x }` → `do { ...; m }`; `do { x <- m; pure (f x) }` → `f <$> m`; `do { x <- pure y; ... }` → `do { let x = y; ... }`; `_ <- traverse f xs` → `traverse_ f xs` (eliminates unused `List` allocation). |
| `Pattern.hs` | `idiom/if-else-ladder`, `idiom/redundant-guard`, `idiom/redundant-case`, `idiom/redundant-let-where`, `idiom/chained-let`, `idiom/case-pyramid` | `SafeAuto` / `Suggested`: 3+ branch `if-else` → guarded `case`; `\| True -> e` simplification; `let a = 1 in let b = 2 in e` → grouped `let` block. |
| `Import.hs` | `idiom/merge-imports`, `idiom/redundant-import-alias`, `idiom/open-import` | `SafeAuto` / `Suggested`: merges duplicate imports of one module, drops `import m as m`, narrows open imports via `IdentityIndex`. |
| `Stutter.hs` | *Deferred* | Left off pending future single-line import syntax for primary type + module alias. |
| `Export.hs` | `arch/missing-export-list`, `idiom/redundant-self-reexport` | `Suggested`: synthesizes minimal explicit `export` list from workspace references. |
| `Naming.hs` | `idiom/naming-case`, `idiom/type-prefixed-name` | `Suggested`: `kebab-case` values/fields/modules, `PascalCase` types/sigs/effects/ctors (excluding `foreign import`), plus module/type prefix stripping. *(Acronym-casing checks are deferred.)* |
| `NewType.hs` | `idiom/single-field-delegate` | `Suggested`: Cinch `SingleCtorWrapper` is already unboxed; suggests `opaque` or `#[delegate(Sig)]` over handwritten forwarding boilerplate. |
| `Duplicate.hs` | `slop/duplicate-do-sequence`, `slop/structural-clone` | `Architectural`: repeated 4+ statement `do` sequences or duplicate `case` arm RHS bodies. |
| `NumLiteral.hs` | `idiom/numeric-underscores` | Controlled by `[lints.style].numeric_underscores`. |
| `Smell.hs` | `arch/long-function`, `arch/many-params`, `arch/wide-import-closure` | `Architectural`. |
| `Restrict.hs` | `arch/canonical-import-alias`, `arch/internal-frontier`, `compiler/HideSymbol` | Enforces canonical `as` qualifiers and scoped module/symbol boundaries. |
| `Comment.hs` / `Pragma.hs` / `Extensions.hs` | `idiom/duplicate-attr`, `idiom/unused-allow-lint`, `idiom/malformed-doc-comment` | `SafeAuto` / `Warning`: catches duplicate `#[...]` attributes and dead `#[allow(...)]` suppressions. |
| `Unsafe.hs` | `slop/trust-escape` & `meta/safe` | Governed by `UsesUnsafe` + `compiler/HideSymbol` (`#![safe]`). |

---

## 3. Algebraic Rule Groups (`data/hlint.yaml` Translated to Cinch)

- **Boolean & Ordering (`hlint/bool`, `hlint/ord`):** `x == True` → `x`, `x == False` → `not x`, `not (not x)` → `x`, `if c then True else False` → `c`, `if c then True else y` → `c || y`, `if c then y else False` → `c && y`, `if a then t else if b then t else f` → `if a || b then t else f`, `not (a == b)` → `a /= b`, `not (a < b)` → `a >= b` (total `Ord`), `compare x y == Less` → `x < y`, `if a >= b then a else b` → `foldable/larger a b`, `head (sort xs)` → `foldable/minimum xs`, `last (sort xs)` → `foldable/maximum xs`, `reverse (sort-by cmp xs)` → `sort-by (flip cmp) xs`.
- **Lists & `Foldable` (`hlint/list`, `hlint/foldable`):** `map f (map g xs)` → `map (compose f g) xs`, `map identity xs` → `xs`, `list/concat (map f xs)` → `concat-map f xs`, `concat-map f (map g xs)` → `concat-map (compose f g) xs`, `foldr f z (map g xs)` → `foldr (compose f g) z xs`, `length-nat xs == 0` / `xs == []` → `is-empty xs`, `length-nat xs > 0` / `xs /= []` → `not (is-empty xs)`, `is-empty (filter f xs)` → `not (any f xs)`, `or (map p xs)` → `any p xs`, `and (map p xs)` → `all p xs`, `any (compose not f) xs` → `not (all f xs)`, `not (elem x xs)` ↔ `not-elem x xs`, `any (\x -> x == a) xs` → `elem a xs`, `find-index (\x -> x == a) xs` → `elem-index a xs`, `head (filter p xs)` → `find p xs`, `nth 0 xs` → `head xs`, `head (reverse xs)` → `last xs`, `reverse (reverse xs)` → `xs`, `(take n xs, drop n xs)` → `split-at n xs`, `fst (split-at n xs)` → `take n xs`, `snd (split-at n xs)` → `drop n xs`, `last (scanl f z xs)` → `foldl f z xs`, `foldr (&&) True` → `and`, `foldr (||) False` → `or`, `foldl (+) 0` → `sum`, `foldl (*) 1` → `product`, `sort-by compare` → `sort`, plus **all 35 `foldable/* (to-list c) ==> foldable/* c` zero-allocation eliminations** and `map/from-pairs []` → `map/empty`.
- **`Option` & `Result` (`hlint/option`, `hlint/result`):** `option/maybe d identity x` → `option/from d x`, `option/maybe None Some x` → `x`, `option/maybe False (const True) x` → `is-some x`, `not (is-none x)` ↔ `is-some x`, `cat-options (map f xs)` → `filter-map f xs`, `filter-map identity xs` → `cat-options xs`, `filter-map f (map g xs)` → `filter-map (compose f g) xs`, `is-some (f <$> x)` → `is-some x`, `either Err (compose Ok f) r` → `result/map f r`, `either (const None) Some r` → `result/to-option r`, `is-ok (f <$> r)` → `is-ok r`.
- **Category, Combinators, Effects, Math, Char, Text, Optics, & Parse (`hlint/category`, `hlint/domain`):** `\x -> x` → `identity`, `identity x` → `x`, `compose identity f` → `f`, `\(x, y) -> x` → `fst`, `\(x, y) -> y` → `snd`, `(fst p, snd p)` → `p`, `\(x, y) -> (y, x)` → `swap`, `uncurry (curry f)` → `f`, `flip (flip f)` → `f`, `mempty <> x` / `x <> mempty` → `x`, `pure f <*> x` → `f <$> x`, `pure a >>= f` → `f a`, `m >>= pure` → `m`, `(f <$> m) >>= g` → `m >>= compose g f`, `m >>= identity` → `join m`, `const () <$> x` / `x >> pure ()` → `void x`, `sequence (map f xs)` → `traverse f xs`, `traverse identity` → `sequence`, `flip traverse` ↔ `for`, `mutable/modify r (const v)` → `mutable/write r v`, `ptr/cast (ptr/cast p)` → `ptr/cast p`, `c >= '0' && c <= '9'` → `char/is-ascii-digit c` (and lower/upper/alpha), `x + neg y` → `x - y`, `neg (neg x)` → `x`, `string/push-str (s <> "\n") b` → `string/push-line s b`, `view o2 (view o1 s)` → `view (o1 >>> o2) s`, `over o f (over o g s)` → `over o (compose f g) s`, `parse/option None (Some <$> p)` → `parse/optional p`.
