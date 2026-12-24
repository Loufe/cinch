# 12. Ownership, borrowing, and regions

An effect row states what a computation may do; a multiplicity states how many times it may use a value. This prevents protocol mistakes such as joining a task twice, dropping an open resource, or aliasing a mutable buffer. This chapter reads multiplicity annotations, consumes linear resources exactly once, borrows safely with `Ref` and `Mut`, and explains how reference counting reclaims memory.

Use [chapter 1’s shell functions](01-first-program.md#short-commands-for-the-rest-of-the-tutorial) to check and run each complete program with `cinch_check main.cinch` and `cinch_run main.cinch`.

# Before you start

You need function arrows from [chapter 3](03-functions.md), `case` and records from [chapter 4](04-data-and-matching.md), effect rows from [chapter 10](10-effects-and-io.md), and handlers from [chapter 11](11-handlers-and-sequencing.md).

# Read the usage annotation

Multiplicity sits between the parameter type and the arrow: `Int %1 -> Int` must consume its argument once on every execution path.

| Arrow | Meaning | Common use |
| --- | --- | --- |
| `a %0 -> b` | erased; body may not use it at runtime | phantom or proof witness |
| `a %1 -> b` | consumed exactly once on every path | linear resource or token |
| `a %aff -> b` | consumed at most once | resumption `k`, optional close |
| `a %many -> b` | used any number of times | ordinary data (default) |

Unannotated arrows default to `%many`. A `%1` parameter checks every reachable path, enforcing a static usage protocol rather than counting source text appearances.

# Multiplicity can live on the type

A resource protocol is easier to keep honest when the type itself carries the obligation. Put `%1` or `%aff` on a `data` declaration, and every value of that type inherits the contract:

```cinch
data %1 Tx
  | MkTx: Int -> Tx

data %aff Ticket
  | MkTicket: Int -> Int -> Ticket

opaque data %1 Conn
  | MkConn: Int -> Conn
```

`%1` types must be consumed exactly once, `%aff` values may be dropped but not duplicated, and `%many` remains the default. `data %0` is rejected because data declarations are not erased binders. The obligation propagates structurally: `Option Tx`, a tuple containing `Tx`, and a record with a `Tx` field are all linear, and matching the outer value transfers the obligation to the payload. A `%1` parameter whose type is linear must say so explicitly (`commit: Tx %1 -> Int`); unannotated `Tx -> Int` is rejected.

<!-- cinch:run exit=0 -->
```cinch
import data/option

data %1 Tx
  | MkTx: Int -> Tx

commit: Tx %1 -> Int
commit (MkTx n) = n

consume-opt: Option Tx %1 -> Int
consume-opt opt = case opt of
  Some tx -> commit tx
  None -> 0

main: Int
main =
  if consume-opt (Some (MkTx 41)) + consume-opt None == 41
  then 0 else 1
```

Because `Tx` is linear, `Option Tx` is linear too: `Some tx` hands `tx` to `commit`, while `None` introduces no obligation. A `Some _` branch that drops the linear payload fails, and `%1`/`%aff` types never satisfy `Copy` or `Share`; they move to one task or channel instead of being duplicated. See [ownership and memory](../reference/10-ownership-and-memory.md#type-level-multiplicities) for the full structural containment table.

# Exactly once on every path

Two mutually exclusive `if` branches that each use a `%1` argument once satisfy `%1`:

<!-- cinch:run exit=0 -->
```cinch
choose: Bool -> Int %1 -> Int
choose flag value = if flag then value else value

main: Int
main = if choose False 42 == 42 then 0 else 1
```

If one branch drops `value`, the checker reports `used 0 to 1 time(s) (unused on some path)`.

Disjoint record fields count as separate parts of one linear record, so `increment c = Counter { ..c, base = c.base + c.delta }` reads `base` and `delta` once each to build the updated record. Reading the *same* field twice fails:

<!-- cinch:reject contains="but is used 2 time(s)" -->
```cinch
data Counter = { base: Int, delta: Int }

twice: Counter %1 -> Int
twice c = c.base + c.base

main: Int
main = 0
```

```text
cinch: 4:11: multiplicity %1: c must be used exactly once on every path, but is used 2 time(s) (in main.cinch)
```

# A linear value consumed once

Combining a private constructor with a `%1` parameter creates an unforgeable resource protocol:

Fragment:

```cinch
data Permit
  | Permit Int

release: Permit %1 -> Int
release p = case p of
  Permit budget -> budget
```

Every caller holding a `Permit` must pass it to `release` (or another `%1` consumer) once. Hiding the `Permit` constructor behind a module's `export` list ([chapter 8](08-modules.md)) prevents callers from constructing or bypassing it.

# A duplicated or dropped linear value

Using a `%1` value twice fails immediately:

<!-- cinch:reject contains="but is used 2 time(s)" -->
```cinch
duplicate: Int %1 -> Int
duplicate n = n + n

main: Int
main = 0
```

```text
cinch: 2:15: multiplicity %1: n must be used exactly once on every path, but is used 2 time(s) (in main.cinch)
```

Dropping a `%1` value reports `but is never used`. `%aff` allows zero or one use, and `%0` forbids any runtime use. Never work around a protocol error by changing `%1` to `%many`; keep the type honest.

# Copy is controlled by the compiler

`Copy` is a compiler-derived structural signature (`Copy is a compiler-known class with structural instances; it has no user instances`). `copyOut` copies an owned value out of a borrow when its type is `Copy`, and cannot be called on a `%1` value directly because copying counts as a second use:

<!-- cinch:reject contains="cannot be duplicated" -->
```cinch
steal: Int %1 -> Int
steal x = copyOut x

main: Int
main = 0
```

```text
cinch: 2:19: multiplicity %1: copyOut would copy x, but a value bound %1 cannot be duplicated (copying needs a %many binder or a borrow) (in main.cinch)
```

# Borrow when you only need to read

`Ref region a` is a shared read-only borrow, and `Mut region a` is an exclusive mutable borrow. In an input parameter position you can omit the region variable and write `Ref Int` or `Mut Int`; the compiler elaborates it to `forall (s: Region). Ref s Int` / `Mut s Int`. Keeping the explicit region is required when the region appears in a return type or a borrowed view such as `Rows s`.

Calling a function that expects `Ref T` or `Mut T` auto-borrows a local argument in place, without `borrow` or `mutBorrow`:

<!-- cinch:run exit=0 -->
```cinch
peek: Ref Int -> Int
peek value = copyOut value + 1

main: Int
main = let number = 41 in if peek number == 42 then 0 else 1
```

`peek number` borrows `number` for the call without consuming it. Multiple shared `Ref` arguments may alias the same value, while an exclusive `Mut` argument conflicts with another `Mut` or a `Ref` argument in the same call. A `Mut` borrow can also be passed to a helper taking `Ref` without copying. `borrow e` and `mutBorrow e` remain available when you want to introduce a borrow explicitly.

Create an exclusive borrow cell with `mutBorrow` and update it with `refSet` inside a `do` block:

<!-- cinch:run exit=0 -->
```cinch
wrote: Mut Int -> Int
wrote cell = do
  refSet cell 42
  copyOut cell

main: Int
main = do
  observed <- wrote (mutBorrow 41)
  if observed == 42 then 0 else 1
```

`refSet cell 42` updates the borrowed location. The function promises to return an `Int`, while `cell` is still a borrow tied to the caller. Since `Int` implements `Copy`, `copyOut cell` returns the current number by value. The caller keeps the original location.

Two live `Mut` borrows of the same region, or a `Ref` and `Mut` of the same region in one signature, are rejected because a shared read and an exclusive write cannot coexist.

# Loans follow each control-flow path

A linear local moves through `Live`, `BorrowedShared` or `BorrowedMut`, and `Consumed` along each path. The compiler rejects using a value after it is consumed, consuming it while a live borrow still uses it, and conflicting borrows of the same place.

<!-- cinch:reject contains="after it was consumed" -->
```cinch
data %1 Tx
  | MkTx: Int -> Tx

tx-id: Ref Tx -> Int
tx-id r = case r of
  MkTx n -> copyOut n

commit: Tx %1 -> Int
commit (MkTx n) = n

main: Int
main =
  let tx = MkTx 10
      first = commit tx
      second = tx-id tx
  in first + second
```

Loans are non-lexical: a cursor view such as `Rows s` keeps its borrow live only until its last use. After that last use, the owner can be mutated or consumed. Before the last use, consuming the owner or taking a conflicting `Mut` borrow fails with a live-loan diagnostic. A `%aff` value consumed on only one branch and used again after the join is rejected as potentially consumed; a diverging or throwing arm does not take part in the join. For an in-depth treatment of region confinement, same-call aliasing, and `#[repr(value)]` sub-place borrows, see [ownership and memory](../reference/10-ownership-and-memory.md#loan-liveness-and-path-sensitive-state).

# A borrow must not outlive its region

The region checker ensures no borrow escapes the scope that owns its backing storage. In the example below, `~y` creates a local lazy cell whose result is borrowed by `demand y`:

<!-- cinch:reject contains="region escape" -->
```cinch
ignore: a -> Int
ignore x = 1

main: Int
main = ignore (let ~y = 2 in demand y)
```

```text
cinch: 5:16: region escape: a borrow, memo cell or Eval effect of region r#13 leaves its scope in Ref r#13 Int (in main.cinch)
```

Passing `demand y` out of the `let ~y` scope would leave a dangling borrow after the cell is reclaimed, so the compiler rejects it (and similarly rejects closures capturing a borrow across its region). Laziness and memo cells are covered in [chapter 16](16-explicit-laziness.md).

# Reclaim external resources

<span class="support-tag support-tag--planned">Coming soon</span> **`Managed a`, `LocalManaged a`, and `Owned a`.** For resources that live outside the Cinch heap (file descriptors, mapped buffers, GPU handles), the planned external reclamation API wraps an arbitrary payload with its reclaimer:

```cinch
type ReclaimFn a = a -> Unit

managed/new:       Share a => a -> ReclaimFn a -> Managed a
managed/local-new: a -> ReclaimFn a -> LocalManaged a
owned-new:         a %1 -> ReclaimFn a -> Owned a

with-managed:       Ref (Managed a)      -> (forall s. Ref s a -> [..e] b) -> [..e] b
with-local-managed: Ref (LocalManaged a) -> (forall s. Ref s a -> [..e] b) -> [..e] b
with-owned:         Ref (Owned a)        -> (forall s. Ref s a -> [..e] b) -> [..e] b
with-owned-mut:     Mut (Owned a)        -> (forall s. Mut s a -> [..e] b) -> [..e] b
owned-into-raw:     Owned a %1 -> a
```

`Managed a` and `LocalManaged a` are reference-counted Perceus blocks whose last drop runs the pure `ReclaimFn` (`[]` effects); `LocalManaged` is not `Share`able across tasks. `Owned a` is affine and move-only, and `owned-into-raw` disarms the reclaimer before handing back the payload. `type ForeignPtr t = Managed (Ptr t)` and the `foreign/ptr` and `foreign/managed` modules are planned together with this API.

# Clean up and catch typed errors

<span class="support-tag support-tag--planned">Coming soon</span> **`using` and `bracket`.** A `using x <- acquire` statement will scope a disposable resource to the rest of its `do` or `try` block and run `Dispose.dispose x` (or an explicit close function) in LIFO order on normal exit and on `Throw`/`Cancel`/abortive unwinding. Consuming a linear resource early suppresses the normal-exit disposal. `bracket` packages acquire/use/release around a callback with a `Direct` cleanup row.

<span class="support-tag support-tag--planned">Coming soon</span> **`try ... catch` and traces.** A paired `try ... catch` expression will group catch arms by thrown error type, discharging `Throw E` when the arms are exhaustive and re-throwing unmatched errors intact otherwise; `pat with tr -> rhs` binds the trace. Planned cold-pad `meta` attachments, `#[trace]`/`#[redact]`, cleanup receipts, causal chaining, and streaming `SerSink` codecs round out the error report format. See [effects and capabilities](../reference/09-effects-and-capabilities.md#cleanup-on-exit-using-dispose-and-bracket) and [paired try catch and structured exceptions](../reference/09-effects-and-capabilities.md#paired-try-catch-traces-and-streaming-serde).

# What reclamation does at runtime

Cinch reclaims memory through reference counting rather than a tracing garbage collector. Every heap object carries a count incremented on alias (`cinch_dup`) and decremented on drop (`cinch_drop`), freeing the block as soon as its count hits zero. For a deeply unique `%1`/`%aff` value the compiler skips retain/release traffic entirely, emits no `rc == 1` branches, auto-unboxes single-word handles, and can skip atomic cross-task marking.

Static literals and interned `Symbol` cells carry an immortal count (`0`) and are never freed. Objects shared across concurrent tasks switch to atomic reference counting before the task starts so the last thread to drop frees the memory safely.

Running out of heap, stack, or thread budget exits cleanly with status `73`:

```text
cinch: exhausted: heap (100010 bytes)
```

`CINCH_HEAP_LIMIT` caps live heap bytes for testing, keeping runtime exhaustion distinct from application exit codes.

# A program with one handler and one linear resource

<!-- cinch:run exit=0 stdout="42 7\n" -->
```cinch
import data/string as string

effect Ask
  ask: [Ask] Int

data Permit
  | Permit Int

release: Permit %1 -> Int
release p = case p of
  Permit budget -> budget

line: Int -> Int -> String
line a b = string/concat-all [int-to-string a, " ", int-to-string b, "\n"]

main: [IO r] Int
main = do
  let total = handle ask + 2 with Ask
        ask resume k -> k 40
      granted = release (Permit 7)
  written <- ioWrite (string/to-bytes (line total granted))
  0
```

This prints `42 7` and exits `0`: `handle ask + 2 with Ask` resumes with `40` to compute `42`, `release (Permit 7)` consumes the linear `Permit` once, and `ioWrite` prints the formatted line using `main`'s `[IO r]` authority.

# What the compiler enforces

| Rule | Diagnostic family |
| --- | --- |
| `%1` consumed once on every path | `multiplicity %1: ... must be used exactly once on every path` |
| `%aff` consumed at most once | `multiplicity %aff: ... must be used at most once` |
| `%0` never used at runtime | `multiplicity %0: ... is erased and must never be used` |
| `copyOut` cannot duplicate `%1` | `copyOut would copy ... but a value bound %1 cannot be duplicated` |
| `Copy` has no user instances | `Copy is a compiler-known class with structural instances` |
| `Mut` borrows are unique per region | `exclusive borrows are unique; ... would alias another live borrow` |
| Borrows stay within their region | `region escape: ... leaves its scope` |
| Region elision only on input parameters | `region-elided ... input parameter` |
| Linear data is dropped or duplicated | `multiplicity %1: ... must be used exactly once on every path` |
| Use after consume | `use of consumed ...` / `already consumed` |
| Consume while borrowed | `cannot consume ... active ... borrow ... live` |
| Conflicting calls | `conflicting arguments ... exclusively ... Mut` |
| Heap limits exit cleanly | `cinch: exhausted: heap (<n> bytes)` (exit `73`) |

# Diagnostics you will meet

| You wrote | Message |
| --- | --- |
| duplicated `%1` use | `cinch: 2:15: multiplicity %1: n must be used exactly once on every path, but is used 2 time(s) (in main.cinch)` |
| dropped `%1` use | `cinch: 2:11: multiplicity %1: n must be used exactly once on every path, but is never used (in main.cinch)` |
| used `%0` parameter | `cinch: 2:9: multiplicity %0: n is erased and must never be used, but is used 1 time(s) (in main.cinch)` |
| `%aff` used twice | `cinch: 2:16: multiplicity %aff: n must be used at most once, but is used 2 time(s) (in main.cinch)` |
| `copyOut` on `%1` | `cinch: 2:19: multiplicity %1: copyOut would copy x, but a value bound %1 cannot be duplicated ... (in main.cinch)` |
| aliased `Mut` borrow | `cinch: 2:10: region region#844: exclusive borrows are unique; b would alias another live borrow ... (in main.cinch)` |
| escaping borrow | `cinch: 5:16: region escape: a borrow, memo cell or Eval effect of region r#13 leaves its scope in Ref r#13 Int (in main.cinch)` |
| linear `data` dropped | `cinch: 5:3: multiplicity %1: tx must be used exactly once on every path, but is never used (in main.cinch)` |
| use after consume | ``cinch: 4:16: use of consumed `tx`; already consumed at 3:15 (in main.cinch)`` |

# Exercises

1. `consume: Int %1 -> Int` defined as `consume x = if True then x else 0` is rejected. Explain why a constant `True` condition does not satisfy `%1`.
2. Write `describe: Permit %1 -> String` returning `"permit <budget>"` while consuming the permit, and explain what a caller cannot do afterward.

<details><summary>Answer to exercise 1</summary>

Multiplicity checking inspects all syntactic branches regardless of constant conditions. Because the `else` branch returns `0` without consuming `x`, the checker rejects the function as `used 0 to 1 time(s) (unused on some path)`.

</details>

<details><summary>Answer to exercise 2</summary>

`describe p = case p of Permit budget -> string/concat "permit " (int-to-string budget)`. Because `describe` takes `Permit %1`, the permit is consumed when `describe` is called, and the compiler prevents the caller from passing that same `Permit` to `release` afterward.

</details>

Continue with [chapter 13](13-refinements-and-safe-operations.md), where types carry logical predicates that arithmetic and bounds checks rely on.
