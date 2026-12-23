# Linear Resources, Borrow Elision, Perceus Bypass, and Structured Exceptions

**Status:** Draft 0.3 Design & Implementation Specification (spans `seed/`, `seed/runtime/`, `packages/stdlib/`, and self-hosted `compiler/`).

**Related documents:**
- [`ownership-and-reclamation.md`](ownership-and-reclamation.md) — Multiplicities, regions, Perceus RC, ABI 10 block headers
- [`effects-and-concurrency.md`](effects-and-concurrency.md) — Row-typed effects, cooperative bubbling, green-thread fibers
- [`surface-syntax-v2-proposal.md`](surface-syntax-v2-proposal.md) — Draft 0.3 layout, tight punctuation, retired `using (...) =>`
- [`relational-metaprogramming-proposal.md`](relational-metaprogramming-proposal.md) — Convergent `meta` tables and rules
- [`relational-aop-and-instrumentation-proposal.md`](relational-aop-and-instrumentation-proposal.md) — `compiler/WrapFn` instrumentation and middleware

---

## 1. Executive Summary & Guiding Principles

Writing resource-safe, effectful Cinch code previously forced an uncomfortable choice between **static linearity with painful `do`-block plumbing** (as in `packages/stdlib/effect/pty.cinch`, which threads `pty1`, `pty2`, `pty3` and returns `(Pty, Result pty/Error a)` on every step) and **ergonomic `do` blocks backed only by runtime handle checks** (as in `packages/stdlib/effect/file.cinch`).

This specification unifies **seven interlocking mechanisms** into a cohesive resource, error, typeclass-dispatch, and memory-reclamation model with zero hidden footguns and measurable codegen wins:

1. **Type-level multiplicities (`data %1 T`, `data %aff T`) & generalized external reclamation (`Managed a`, `Owned a`):**
   - `data %1 T` makes linear obligations intrinsic to the type (generalizing `Task`'s hardcoded `mentions_task` check structurally across tuples, `Option`, and ADTs).
   - `Owned a` (`%aff`, unique) and `Managed a` (`%many`, Perceus-refcounted `KIND_FINALIZED`) generalize `ForeignPtr` to arbitrary multi-word descriptors (`(Ptr U8, Nat)` for `munmap`, GPU/OS handle pairs) without permitting object resurrection or impure drop side effects.
2. **Region-elided non-consuming borrows (`Ref T`, `Mut T`) & stateful liveness (`Live -> Consumed`):**
   - `Ref T` and `Mut T` in parameter positions desugar via region elision to `forall (s: Region). Ref s T` / `Mut s T`, auto-borrowing `Live` locals at call sites (`exec-tx! tx sql`) as unboxed register words without consuming `%1` ownership or allocating mutable cells.
3. **Single-rule `using` cleanup & fine-grained mockable `#[direct]` effects + `Throw e`:**
   - Operational capabilities (`#[direct] effect Sql`, `effect Fs`) stay separate from `Throw e` and avoid monolithic `IO r` authority, enabling pure in-memory test handlers.
   - `using x <- acquire` scopes `x` to the remainder of the `do`/`try` block and runs `Direct` (non-throwing) `dispose x` in LIFO order on **every** unconsumed exit (normal completion, `Throw`, or `Cancel`), while statically eliding normal-exit disposal if `x` is explicitly `%1`-consumed earlier.
4. **Paired `try ... catch` layout & world-class, wire-serializable exception traces:**
   - `try` opens an implicit `do`-statement block paired with `catch` at any indentation depth (never colliding with column-1 top-level declarations).
   - Cold `YIELD_ABORT` pads capture static `.rodata` frame spans, lazy user-defined `meta expr` payloads (zero happy-path instructions), `using` cleanup receipts, causal chains across rethrows, and folded period-$1..8$ recursion cycles—carrying format-agnostic `Throwable` / `Serialize` + open user constraint dictionaries so exceptions serialize/deserialize directly into **any** user-chosen serde format (MsgPack, CBOR, Gob, Bincode, JSON, Sentry, custom wire protocols) with zero intermediate `value/Value` trees.
5. **Multiplicity-driven Perceus RC, `Reuse`, and `cinch_mark_mt` elision:**
   - Statically unique (`%1` / `%aff`) values and cross-module `Ref`/`Mut` borrows skip reference-count traffic, runtime `rc == 1` branches, and cross-task `cinch_mark_mt` atomic subgraph walks.
6. **Coherent prioritized instance resolution (`resolve instance`) & relative `WrapFn` DAGs:**
   - Leverages Cinch's strict no-orphan law, stratification, and prefix-apartness checking to let signatures define an ordered preference ladder (`| bytes: a ~ Bytes => ... | protobuf: Protobuf a => ... | json: Json a => ...`) and replaces numeric `WrapFn` priorities with relative `outer_of`/`inner_of` DAGs.
7. **Strict `let` / `where` purity & explicit mutation sequencing in `do`:**
   - Every `let`, `letrec`, and `where` value binding must be pure (`[]`, allowing only local lazy `~` memo `Eval r` discharged by its own block)—closing the loophole where `LocalForm::Plain` allowed effects outside `do`, tagging all in-place mutators (`refSet`, `slots-write`/`take`/`clear`, `buf-push-*`/`set-*`, `raw-store-*`) with `[Mut r]` / `[IO r]`, and migrating all `let _ = mutate!` sites across `compiler/`, `packages/stdlib/`, and `packages/` to explicit `do` sequencing (`<-` and `do` statements).

---

## 2. Surface Syntax & Layout Grammar

### 2.1 Grammar Extensions (EBNF)

```ebnf
data_decl        ::= ("opaque")? "data" multiplicity? ConId type_binder* data_body
multiplicity     ::= "%0" | "%1" | "%aff" | "%many"

resolve_inst     ::= ("named")? "resolve" "instance" (VarId ":")? ConId type_binder+
                     ("extending" ConPath type_atom*)?
                     "{" resolve_clause (";" resolve_clause)* "}"
resolve_clause   ::= "|" (VarId clause_order? ":")? constraint_guard "=>" instance_body
clause_order     ::= "(" order_rel ("," order_rel)* ")"
order_rel        ::= ("before" | "after") VarId
constraint_guard ::= constraint | "(" constraint ("," constraint)* ")" | type "~" type

borrow_type      ::= ("Ref" | "Mut") type_atom                 (* region-elided: param position *)
                   | ("Ref" | "Mut") region_atom type_atom     (* explicit region variable/name *)

do_stmt          ::= "using" irrefutable_pat "<-" term ("with" term)?
                   | "meta" witness_pack? term
                   | "let" local_block
                   | irrefutable_pat "<-" term
                   | irrefutable_pat "<-?" term
                   | term

witness_pack     ::= "@{" ConPath ("," ConPath)* "}"

try_expr         ::= "try" do_block "catch" catch_block
catch_block      ::= "{" catch_arm (";" catch_arm)* "}"        (* virtual braces via layout *)
catch_arm        ::= pat ("|" guard)? ("with" VarId)? "->" term
```

Draft 0.3 retired `using (...) =>` on constrained types (`compiler/cinch/parse/retired.cinch`), so `using` is completely unambiguous as a `do`-statement keyword. `try` and `catch` become reserved keywords in the expression namespace; the legacy library helper `effect/throw/catch` (`([Throw e, ..r] a) -> [..r] Result e a`) is renamed `try-result` (with a targeted diagnostic on bare `catch expr`).

### 2.2 Layout Rules for `try ... catch`

`seed/src/layout.rs` and `compiler/cinch/lex/layout.cinch` track `try_stack: Vec<(usize, u32)>` using the **exact same paired-delimiter discipline** as `handle_stack` (`handle ... with`):

1. **`try` records its enclosing statement column** (`enclosing_col`) and opens an implicit `do`-statement block (unless followed by explicit `{`), so users never write `try do`.
   - If the token after `try` is on the *same* line (`try (fetch! id) catch ...`), the implicit block closes as soon as `catch` is encountered.
   - If `try` is followed by an indented newline, the statement block runs at `stmt_col > enclosing_col`.
2. **`catch` pops `try`'s implicit block and suppresses `;` at `enclosing_col`:**
   - When `Tok::Catch` appears at `col == enclosing_col` (where `try_stack.last()` matches `(stack.len(), enclosing_col)` after popping inner implicit blocks with `col > enclosing_col`), layout suppresses the enclosing block's virtual `;`, pops `try_stack`, and opens `catch`'s arm block (`arm_col > enclosing_col` or explicit `{ ... }`).
3. **Top-level safety:** At the top of an equation (`f x =\n  try ...`), `enclosing_col` is `>= 3` (strictly greater than column 1), so `catch` **never** sits at column 1 and never visually mimics a top-level declaration.

```cinch
process-batch!: BatchId -> Path -> [Fs, Sql, Throw BatchError] Summary
process-batch! batch-id cache-path = do
  cached <- try
    using f <- file/open! cache-path
    Some (file/read-bytes! f)
  catch
    NotFound   -> None
    e: fs/Error -> throw (BatchCacheCorrupt cache-path e)

  receipt <- with-tx! \tx -> do
    try
      write-items! tx batch-id cached
    catch
      DuplicateKey k -> resolve-conflict! tx k
    finalize-batch! tx batch-id

  summarize receipt
```

---

## 3. Type-Level Multiplicities (`data %1`, `data %aff`) & Structural Containment

### 3.1 Multiplicity Lattice & Intrinsic `type_mult`

Runtime value multiplicities form a strictness join-semilattice `%many < %aff < %1` (`%0` remains orthogonal compile-time erasure). Every nominal type `T` carries a declared base multiplicity `decl_mult(T)` in `{%many, %aff, %1}` (defaulting to `%many`; `Task` becomes `opaque data %1 Task (r: Region) a`, retiring the hardcoded `mentions_task` check in `seed/src/check.rs`).

The effective intrinsic multiplicity `type_mult(τ)` of any type `τ` is computed structurally:

| Type `τ` | `type_mult(τ)` | Reason |
| --- | --- | --- |
| Scalars, `Ref r a`, `Fn` | `%many` (or capture-derived for closures) | Shared borrows and scalars are freely copyable |
| `Mut r a`, `[E] a`, `Thunk [E] a` | `%aff` | Exclusive borrows cannot duplicate; thunks force at most once |
| `Adt(T, args)` | `join(decl_mult(T), type_mult(non-erased fields))` | Prevents hiding a `%1` or `%aff` value inside `Some`, `Ok`, or a record/tuple |
| `(τ₁, …, τₙ)` / `Sigma` | `join_i(type_mult(τ_i))` | Product is as strict as its strictest component |

### 3.2 Signature Honesty & Pattern Transfer

1. **Local binders (`let`, `<-`, `case` patterns):** Automatically inherit `type_mult(τ)` as their obligation. Binding `tx <- begin-tx!` where `data %1 Tx` immediately obligates `tx` to be consumed once on every path; discarding `begin-tx!` as a bare expression statement fails `%1` checking on the implicit `_` binder.
2. **Function parameter arrows (explicit contract rule):** If `type_mult(T) == %1`, a function taking `T` by value **must** write `T %1 -> ...` (or borrow via `Ref T` / `Mut T`), never an unannotated `T -> ...` (generalizing `check_handle_param`). Readers can always tell from a signature alone whether a call **consumes** `T %1` or **borrows** `Ref T` / `Mut T`.
3. **Pattern matching & field projection:**
   - Matching a `%1` scrutinee (`case opt-tx of { Some tx -> ...; None -> ... }`) consumes `opt-tx` once and binds `tx` at `%1` inside `Some`, while `None` introduces zero linear binders.
   - Disjoint field projections on a `%1` record (`Counter { a = c.a, b = c.b + 1 }`) consume `c` once when every `%1` field of `c` is projected once (any `%aff` or `%many` fields may be omitted and dropped).
4. **`Copy` / `Share` exclusion:** Any type with `type_mult(τ)` in `{%1, %aff}` does not satisfy `Copy` or `Share` (it may only cross a `spawn` / `Channel` boundary by single-owner move transfer, never shared aliasing).

---

## 4. Non-Consuming Borrows, Region Elision, and Stateful Liveness

### 4.1 Deterministic Region Elision (`Ref T`, `Mut T`)

Cinch has **one** borrow type system—`Ref (r: Region) a` and `Mut (r: Region) a`—with deterministic region elision in signatures so the 95% case (borrowing a handle for the duration of a call) requires zero region variables:

| Written in signature | Elaborated scheme | When to use |
| --- | --- | --- |
| `exec-tx!: Mut Tx -> String -> [Sql, Throw sql/Error] Unit` | `forall (s: Region). Mut s Tx -> String -> [Sql, Throw sql/Error] Unit` | Call-scoped exclusive access (95% of stateful handle operations) |
| `tx-id: Ref Tx -> TxId` | `forall (s: Region). Ref s Tx -> TxId` | Call-scoped read-only inspection |
| `query-cursor!: Mut s Tx -> String -> [Sql, Throw sql/Error] Rows s` | `forall (s: Region). Mut s Tx -> String -> [Sql, Throw sql/Error] Rows s` | Returned view/cursor `Rows s` must keep `tx` borrowed after call returns |

**No implicit output-lifetime guessing:** Omitting the region parameter on `Ref` / `Mut` is valid **only** in input parameter positions. Any `Ref`, `Mut`, or region-indexed type (`Rows s`) appearing in a function's return type **must** name its region variable explicitly so lifetime dependencies between inputs and outputs are never hidden.

### 4.2 Call-Site Auto-Borrowing & Register Representation

When an argument expression `e` checks against an expected type `Ref s T` or `Mut s T` (where `e` has type `T`, not already `Ref`/`Mut`):

1. **No `%1`/`%aff` consumption:** Borrowing a place `x` (or projection chain `x.f.g`) records a **scoped loan** `(x, place, kind ∈ {Shared, Exclusive}, region = s)` instead of incrementing `x`'s consumption count.
2. **Zero mutable-cell allocation for non-reassigned borrows:** Unlike `mutBorrow v` for `refSet` scalar mutation, borrowing a local `x: T` as `Ref s T` or `Mut s T` passes `x`'s uniform 64-bit word directly in a register (`Class::Raw` non-owning ABI). Mutable cell boxing is reserved exclusively for local `mutBorrow` bindings targeted by `refSet`.

### 4.3 Path-Sensitive Lifecycle State Machine (`Live -> Consumed`)

Every `%1` and `%aff` local `x` is checked sequentially as a state machine along each control-flow path (`Live` -> `BorrowedShared` / `BorrowedMut` -> `Live` -> `Consumed`):

1. **No use-after-consume:** Any borrow, projection, or move of `x` when `x` is `Consumed(span)` fails naming the consuming call span.
2. **No consume-while-borrowed:** Moving `x` (`commit-tx! tx`) while a region `s` borrowing from `x` is still live in a surviving local (such as an open `rows: Rows s`) fails at compile time.
3. **Call & region exclusivity:** An active `Mut s` loan on `x` forbids any overlapping `Ref` or `Mut` loan on `x` within `s` (statically rejecting `pipe-copy! f f` and capturing `Mut s` across `spawn` or `par-both`).
4. **Branch join rule:** At an `if`/`case` join point that continues execution, `%1` locals (including `using`-guarded locals; §6.2) must have identical states (`Live` in all continuing arms, or `Consumed` in all continuing arms). Arms that diverge or abort (`throw`) do not participate in the normal continuation join.

---

## 5. `Managed a` and `Owned a`: Generalized External Reclamation

Cinch separates **external resource reclamation** into two payload-polymorphic building blocks (where `a` may be `Ptr T`, `{ ptr: Ptr U8, len: Nat }` for `munmap`, `{ device: U64, buffer: U64 }` for GPU handles, or an OS handle word):

| Type | Multiplicity | `Share` across tasks? | Representation | When reclaimer runs |
| --- | --- | --- | --- | --- |
| `Managed a` | `%many` | Yes (requires thread-safe reclaimer) | `KIND_FINALIZED` Perceus heap block | Last Perceus ref drops (`rc == 0`, atomic after `cinch_mark_mt`) |
| `LocalManaged a` | `%many` | **No** (`!Share`) | `KIND_FINALIZED` Perceus heap block | Last Perceus ref drops on originating thread |
| `Owned a` | `%aff` (`data %aff`) | Move-only (`%aff` transfer) | Unboxed `(a, ReclaimFn a)` or unique block | Static Perceus scope/unwind drop site (zero RC traffic) |

`type ForeignPtr t = Managed (Ptr t)` is provided as a zero-cost type alias in `foreign/ptr`, and domain bindings wrap `Managed`/`Owned` in `#[repr(transparent)] opaque data`.

### 5.1 Core API & Safety Guarantees

```cinch
type ReclaimFn a = a -> Unit

managed-new:       Share a => a -> ReclaimFn a -> Managed a
local-managed-new: a -> ReclaimFn a -> LocalManaged a
owned-new:         a %1 -> ReclaimFn a -> Owned a

with-managed:     Ref (Managed a) -> (forall s. Ref s a -> [..e] b) -> [..e] b
with-owned:       Ref (Owned a)   -> (forall s. Ref s a -> [..e] b) -> [..e] b
with-owned-mut:   Mut (Owned a)   -> (forall s. Mut s a -> [..e] b) -> [..e] b
owned-into-raw:   Owned a %1 -> a
```

1. **No premature drop:** `with-managed` holds `Ref (Managed a)` live across the callback's region `s`, preventing Perceus from dropping the wrapper while an FFI call uses the inner pointer.
2. **Structural non-resurrection:** When `rc == 0` on a `KIND_FINALIZED` block, `cinch_drop` invokes `reclaim(payload_a)`—never passing the dying `Managed a` block itself.
3. **Purity & `nounwind` preservation:** `ReclaimFn a` has empty effect row `[]` (`nounwind`). Ordinary algebraic `data` types never run arbitrary user `Drop` hooks.

### 5.2 Runtime ABI (`KIND_FINALIZED` in `seed/runtime/src/block.rs` & `rc.rs`)

- Allocates one unused 5-bit block kind `KIND_FINALIZED`.
- Block layout: `[header (64b) | reclaim_fn_ptr (64b) | payload words of a...]`, reusing the standard 16-bit counted-field mask in `bits 48..63` (or escaped descriptor) for any `Obj`/`TObj` slots inside `a`.
- `cinch_drop`'s hot `KIND_CTOR` path adds zero branches.

---

## 6. `using`, `Dispose`, `bracket`, and Mockable Fine-Grained Effects

### 6.1 Fine-Grained `#[direct]` Capability Effects + `Throw e`

```cinch
#[direct]
effect Sql
  begin-tx!:    [Sql, Throw sql/Error] Tx
  exec-tx!:     Mut Tx -> String -> [Sql, Throw sql/Error] Unit
  query-tx!:    Mut Tx -> String -> [Sql, Throw sql/Error] List Row
  commit-tx!:   Tx %1 -> [Sql, Throw sql/Error] Unit
  rollback-tx!: Tx %1 -> [Sql] Unit
```

Because `Sql` is `#[direct]` (all operations resume tail-resumptively at most once; abortive failures go through `Throw sql/Error`), `[Sql]` satisfies `Direct [Sql]`: `rollback-tx!` is statically guaranteed never to `Throw` during unwind, while remaining interceptable by pure in-memory `handle ... with MockSql` unit tests without `IO r`.

### 6.2 `Dispose` and the Single Rule for `using`

```cinch
signature Dispose a (e: Row)
  dispose: Direct e => a %1 -> [..e] Unit
```

**Single Rule for `using`:** `using x <- acquire` (or `using x <- acquire with close_fn`) binds `x` for the remainder of the enclosing `do` or `try` block. Whenever control exits that block—**either** by normal completion at the bottom **or** by unwinding (`Throw` / `Cancel` / abortive handler)—if `x` is still `Live`, Cinch invokes `dispose x` (or `close_fn x`) in reverse (LIFO) acquisition order.

1. **Unwind-safety discharge:** `check_no_live_linear_across_abort` permits a `%1` binding `x` to remain `Live` across `[Throw ...]` calls iff guarded by `using` or `bracket`.
2. **Static elision on early `%1` consumption:** Explicitly consuming `x` before block exit (e.g. `file/sync-close! out-f`) transitions `x` to `Consumed` and statically omits normal-exit `dispose x` without runtime drop-flag booleans.
3. **Symmetric vs. Asymmetric resources:** Symmetric handles (`File`, `sql/Stmt`, `sql/Rows`, `Socket`, `Pty`) implement `Dispose`; asymmetric commit/rollback handles (`Tx`) **omit** `Dispose` (preventing silent rollback when forgetting `commit-tx!`) and provide `with-tx!` over `bracket`:

```cinch
bracket: Direct clean =>
  [..e] a ->
  (a %1 -> [..clean] Unit) ->
  (a %1 -> [..e] Unit) ->
  (forall s. Mut s a -> [..e, ..clean] b) ->
  [..e, ..clean] b
```

---

## 7. Multiplicity-Driven Perceus RC, `Reuse`, and `cinch_mark_mt` Elision

After representation specialization, every concrete type `τ` is classified as `Shared` (`%many`), `ShellUnique` (`%1`/`%aff` outer block with `>= 1` `%many` `Obj`/`TObj` field), or `DeepUnique` (`%1`/`%aff` transitively free of `%many` `Obj`/`TObj` leaves):

| Optimization | `ShellUnique` (`%1`/`%aff`) | `DeepUnique` (`%1`/`%aff`) | `Ref T` / `Mut T` Borrow |
| --- | --- | --- | --- |
| **1. Zero `cinch_dup` emissions** | Yes (0 `Dup` on outer value) | Yes (0 `Dup` anywhere in subgraph) | Yes (`Class::Raw` borrow) |
| **2. Headerless unboxing** (single-ctor / `#[repr(value)]`) | Unboxed registers/struct, no 64-bit RC header | Unboxed registers/struct, no 64-bit RC header | Single 64-bit word / register |
| **3. Branchless pattern-match & `Reuse`** | No `if (rc == 1)` branch; 0 field `Dup`s; unconditional `Reuse` / `cinch_free_unique` | No `if (rc == 1)` branch at any level; 100% `#[fip]` reuse | Zero `Dup` on borrowed field projections |
| **4. Branchless COW buffer updates** | Elides `ensure_unique` on outer buffer | Elides `ensure_unique` across nested containers | Exclusive `Mut` in-place write |
| **5. Skip `cinch_mark_mt` & atomic RC on task transfer** | Skips unique spine; marks only `%many` leaf fields | **100% `cinch_mark_mt` bypass**; receiver keeps non-atomic/zero-RC ops | (`Mut` never crosses tasks; `Ref` marks shared) |

Because `Ref T` and `Mut T` are part of the `.cinchif` signature contract, **cross-module calls use the borrowed ABI directly across separate `.o` boundaries** (`LoweringLocal` / `LoweringModule`) with zero caller `Dup` / callee `Drop` traffic.

---

## 8. `try ... catch`, World-Class Stack Traces, User `meta`, and Format-Agnostic `Serde`

### 8.1 Multi-Error Row Discharge on `try ... catch`

Grouping `catch` arms by error type `Eₖ`: exhaustive pattern sets for `Eₖ` discharge `Throw Eₖ` from `body`'s effect row; partial arm sets keep `Throw Eₖ` in the row and re-bubble unmatched values with their original trace intact. `pat with tr -> rhs` binds `tr: Trace`. All `using` bindings inside `try` dispose *before* `catch` executes.

### 8.2 Constrained `throw`, Streaming `SerSink`, and Cold-Pad `meta`

1. **Constrained `throw`:** `throw: Throwable e => e -> [Throw e] a` requires `%many` value data (preventing smuggling open `%1` handles inside thrown errors) plus `Throwable` dictionary evidence (and optional extra trait witnesses `throw @{Retryable, ToGrpcStatus} err`).
2. **Monomorphic streaming `SerSink` (`data/serde`):**
   `Serialize` targets a concrete callback record `SerSink (r: Region) err` parameterized only by erased `Region` and uniform `err`, compiling `serialize-into` to **one monomorphic function pointer** per type. Any user format (`MsgPack`, `CBOR`, `Gob`, `Bincode`, `JSON`, `Sentry`, custom binary protocols) streams live Cinch error and `meta` ADTs directly into its output buffer with zero intermediate `value/Value` trees.
3. **Zero-happy-path-cost `meta` & static `.rodata` `CallSiteMeta`:**
   - Each potentially aborting call site emits a static `.rodata` `CallSiteMeta` indexed by `u32` `CallSiteId` (working in stripped release builds and `wasm32`).
   - `meta expr` (and `meta @{C1, C2} expr`) emits **zero instructions** when `yielding == YIELD_NONE`; only the cold `YIELD_ABORT` pad evaluates `expr` and pushes `ErasedAttachment` onto the unwinding frame (queryable in-process via `trace/metas @OrderMeta tr` or `trace/with-witness @MyTrait`, and serializable across any `SerSink`).
   - `#[trace]` auto-captures function parameters on abort; `#[redact]` masks sensitive types (`"<redacted>"`); `using` appends `CleanupReceipt`s.
4. **Causal chaining & bounded-window recursion folding:**
   - `EffectState.active_cause` chains inner `(ErasedAttachment, TraceSegment)` automatically whenever a `catch` arm throws a translated error, and resets in $O(1)$ on normal recovery.
   - Online period-$1..8$ cycle compression folds both direct and mutual recursion in $O(1)$ memory (retaining entry + innermost failing frames), and a fiber-local `(tail_site_id, tail_trips)` counter annotates `musttail` loops without growing stack frames.
5. **Deserialization (`Caught e`, `TypeRegistry`, `ErrorReport repr`):**
   - `deserialize-caught` uses a `TypeRegistry` (populated via `meta rule` over `Deserialize` instances) to reconstruct live typed inner `cause` and `meta` ADTs across the wire in any `Deserializer` format; `ErrorReport repr` supports schema-free crash collectors over format-native dynamic values (`MsgPackValue`, `CborValue`, `value/Value`).

---

## 9. Coherent Prioritized Resolution (`resolve instance`), `WrapFn` DAGs, and Pure `let`

### 9.1 Sealed & Policy-Extended `resolve instance` Ladders

To solve Temporal-style optimal codec selection (*"use `Protobuf a` if implemented, else `MsgPack a`, else `Json a`"* without `Via*` wrappers or GHC overlapping-instance incoherence):

```cinch
signature PayloadCodec policy a
  codec-encoding: Symbol
  encode-payload: a -> Bytes
  decode-payload: Bytes -> Result CodecError a

data DefaultPolicy

resolve instance PayloadCodec DefaultPolicy a
  | unit:     a ~ Unit   => ...
  | bytes:    a ~ Bytes  => ...
  | protobuf: Protobuf a => ...
  | msgpack:  MsgPack a  => ...
  | json:     Json a     => ...
```

Global coherence and substitution stability are guaranteed by five rules:
1. **Strict No-Orphan Sealing:** Every unnamed `instance D (K ...)` lives in `def_mod(D)` or `def_mod(K)` and exports unconditionally in `.cinchif`, making negative instance absence a closed-world invariant across separate `.o` builds.
2. **Priority-0 Direct Home-Module Override:** Explicit concrete `instance C T` takes priority 0 over `C`'s ladder.
3. **Prefix Apartness:** Clause `k` fires for `C σ` iff clauses `1 .. k-1` are universally unsatisfiable for all ground substitutions of `σ`'s free variables and clause `k` holds (suspending cleanly as `C a =>` on polymorphic variables instead of prematurely falling back).
4. **Stratification:** Negative fallback edges `C -> D` must be acyclic across signature SCCs.
5. **Auditability:** Winning clauses record in `meta/resolved-instances` for compile-time `meta lint` verification.

**Interaction with `named instance` & `extending` DAGs (no magic integer priorities):**
- Unnamed `resolve instance` clauses match only unnamed coherent instances (importing a `named instance` never flips implicit resolution).
- `named resolve instance name: C a` defines an opt-in named ladder allowed to wire `named instance`s into clauses; defining a local `data AppPolicy` makes the app module `AppPolicy`'s home module so `resolve instance PayloadCodec AppPolicy a extending (PayloadCodec DefaultPolicy a)` can splice named clauses using relative `(before ...)` / `(after ...)` DAG edges with 100% coherence, multi-policy coexistence in one binary, and static `.o` inlining.

### 9.2 Eliminating Numeric `priority: Int` in `compiler/WrapFn` (Relative Wrapper DAGs)

`compiler/WrapFn` (`seed/src/wrap_fn.rs`, `packages/stdlib/meta/compiler.cinch`, `compiler/cinch/meta/tables.cinch`) replaces `priority: Int` / `wrap/priority` (and silent alphabetical tie-breaking on non-commuting `Around` middleware!) with relative DAG edges:

- `CompilerWrapFn` replaces `priority: Int` with `outer_of: List Symbol` and `inner_of: List Symbol` (`wrap/outer-of`, `wrap/inner-of`), complemented by `meta table compiler/WrapOrder = { outer: Symbol, inner: Symbol, target: Option Symbol, span: Span }` (`wrap/order`) for ordering third-party wrappers externally.
- `Observe` defaults outside `Around` unless an explicit path puts `Around` outside `Observe`.
- Cycles fail with `E-META-WRAP-CYCLE`; two `Around` rows on the same `target` with no directed path between them fail with `E-META-WRAP-UNORDERED` (while non-interfering `Observe` pairs canonicalize deterministically).

### 9.3 Strict Purity of `let` / `where` Blocks & Honest Mutation Effects

To guarantee that **effects and mutations are never evaluated outside `do` / `try` sequencing (`<-` and `do` statements)**:
1. **Universal `let` / `letrec` / `where` value-binding purity:** Every strict value binding in `let ... in`, `letrec`, `where`, and pattern-guard locals must unify its performed effect row with `[]` (permitting only a block's own discharged `~` memo `Eval r` label). Defining local functions (`let f x = do ...`) or suspended `[E] a` thunks remains pure at binding time.
2. **No untracked in-place mutation intrinsics:** `refSet m val` (where `m: Mut r a`) performs `[Mut r]`, and low-level buffer/slot mutators across `packages/stdlib/data/mutable/*`, `packages/stdlib/store/lsm/*`, `compiler/selfhost/*`, and `packages/*` declare their `[Mut r]` / `[IO r]` effect rows honestly and sequence mutations via `do` blocks rather than `let _ = ...`.

---

## 10. Compiler Architecture, `.cinchif` Contract, and Implementation Slices

Every slice must land with full self-hosted parity (`seed/` + `compiler/`), pass `tooling/check-compiler-layout.sh`, preserve `LoweringScope`, and reach the Stage 3 fixed point.

| Slice | Scope (`seed/` + `compiler/` + tests) | Key Verification Gate |
| --- | --- | --- |
| **Slice 0a: `compiler/WrapFn` Relative DAG Ordering** | Replace `priority: Int` / `wrap/priority` with `outer_of`/`inner_of` + `compiler/WrapOrder` across `seed/src/wrap_fn.rs`, `packages/stdlib/meta/compiler.cinch`, `compiler/cinch/meta/*`, and `design/relational-aop-and-instrumentation-proposal.md`; reject cycles (`E-META-WRAP-CYCLE`) and unordered `Around` pairs (`E-META-WRAP-UNORDERED`) | `m1_3d_wrap_fn` + `meta_compiler_builders` updated + unordered-`Around` / cycle / `WrapOrder` tests + Stage 3 fixpoint |
| **Slice 0b: Pure `let`/`where` & Honest Mutation Sequencing** | Enforce `performed == []` on all `let`/`letrec`/`where` value bindings in `seed/` and `compiler/`; make `refSet` perform `[Mut r]`; audit & migrate `let _ = mutate!` sites across `compiler/`, `packages/stdlib/`, and `packages/` into `do` (`<-` / statements) | Compile-fail tests rejecting `[IO r]`/`[Mut r]`/`refSet` in `let` & `where`, full stdlib/compiler/packages test suite + Stage 3 fixpoint |
| **Slice 1: Type Multiplicities & Perceus Uniqueness Bypass** | `data %1` / `data %aff` syntax, structural `type_mult` (retiring hardcoded `mentions_task`), `.cinchif` `mult` transport, `ShellUnique`/`DeepUnique` classification, Perceus `Dup`/branchless-`Reuse`/`cinch_mark_mt` elision | `CINCH_RC_DEBUG=1 CINCH_LEAK_CHECK=1`, `cinch emit-ir` verifying 0 `cinch_dup` / 0 `rc == 1` branches / 0 `cinch_mark_mt` on `DeepUnique`, Stage 3 fixpoint |
| **Slice 2: Region Elision & Non-Consuming Linear Borrows** | `Ref T` / `Mut T` parameter region elision, call-site auto-borrowing without cell boxing, `Live -> Consumed` + loan-overlap checker (`check_loans.rs` / `infer/loans.cinch`), cross-`.o` borrowed parameter ABI | Compile-fail corpus (use-after-consume, consume-while-borrowed, `f f` aliasing, cross-task `Mut`), cross-module `0` `Dup`/`Drop` IR check, Stage 3 fixpoint |
| **Slice 3: `Managed a` & `Owned a` External Reclamation** | `KIND_FINALIZED` in `seed/runtime/src/block.rs` & `rc.rs`, `Managed a`, `LocalManaged a` (`!Share`), `Owned a` (`data %aff`), `with-managed`/`with-owned*`, `ForeignPtr` alias | Multi-threaded stress tests under `CINCH_RC_DEBUG=1 CINCH_LEAK_CHECK=1`, compile-fail on `LocalManaged` task capture & premature-drop attempts, Stage 3 fixpoint |
| **Slice 4: `using`, `Dispose`, and `bracket`** | `DoStmt::Using`, `Dispose` signature, LIFO normal + `YIELD_ABORT`/`Cancel` unwind lowering, discharge in `check_no_live_linear_across_abort`, static early-consume elision, `bracket` combinator | Path-matrix tests (normal exit, early `Throw`, early `%1` consume + `Throw`, nested `using` LIFO order, continuing-branch mismatch rejection), Stage 3 fixpoint |
| **Slice 5: Coherent Prioritized Resolution (`resolve instance` & `extending` DAGs)** | `resolve instance`, `named resolve instance`, and closed `extending` ladders with named clauses & relative `before`/`after` partial-order DAGs, stratification & cycle checks, prefix-apartness solver (`check_resolve_inst.rs` / `infer/resolve-inst.cinch`), `meta/resolved-instances` audit table | Multi-package coherence tests, `extending` relative-DAG dominance & ambiguity tests, Chalk polymorphic-trap rejection test, Temporal-style `[Unit, Bytes, Protobuf, MsgPack, Json]` codec ladder test, Stage 3 fixpoint |
| **Slice 6: Paired `try ... catch`, Traces, `meta`, and Format-Agnostic `Serde`** | `try ... catch` layout (`try_stack`) & multi-error row discharge, constrained `throw: Throwable e =>` (backed by `resolve instance Throwable`), streaming `SerSink`/`DeSource`, `.rodata` `CallSiteMeta`, cold-pad `meta` + `#[trace]`/`#[redact]`, causal chaining, period-$1..8$ cycle folding | Mutual-recursion folding tests, zero-instruction happy-path IR check for `meta`, heterogeneous `cause` round-trips in binary & JSON codecs with `TypeRegistry` reconstruction, Stage 3 fixpoint |
| **Slice 7: Stdlib Migration to Fine-Grained `#[direct]` Effects + `Throw`** | Migrate/provide mockable `#[direct] effect` + `Throw` surfaces (`effect/fs`, `effect/file`, `effect/sql`, `effect/pty`, `effect/net`) using `data %1` handles, `Mut` borrows, `Dispose`, and `with-tx!` | Pure in-memory mock-handler unit tests (verifying rollback on domain `Throw` without `IO r`) + full Stage 3 target suite |
