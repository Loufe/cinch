# Demand-driven argument promotion

[CT-206](https://github.com/iand675/cinch/issues/274) asks when a caller
can pass just the fields an immutable consumer demands. The motivating
loop builds an eight-word product on each iteration. A function kept
out of line reads words 0, 3 and 7. The old consumer already skipped
the other loads. The caller still allocated 72 bytes, stored every
word, passed a pointer and dropped the object.

## Private worker contract

`cinch/runtime-ir/promotion` constructs a private worker plan from a
single checked clause. It shares the plan between ordinary worker calls
and workers that also return unboxed products. The public function,
callback stubs and separately compiled provider ABI remain intact.
Local lowering cannot assume that another definition stays unchanged
and therefore opts out.

The pre-existing worker rule flattened small constructor expressions
with up to three fields. Sparse demand and reading from an existing box
need a stronger proof.

* Require a single regular constructor with a uniform heap representation,
  no type parameters, and one to sixteen fixed-width integer fields of
  one machine word each. No selected field needs a retain or drop. Disable
  sparse promotion for source tracing and programs using view proxies.
  The total private signature has at most eight parameters. For products
  wider than three words promote only a strict subset of the fields.
* For a constructor pattern or leading single-alternative match, demand
  follows binder uses. Stop at a guard, branch or intervening computation.
  A match that still uses the original record cannot be peeled.
* For named fields, verify that each projected expression selects its
  constructor binder and that the selected slot has the declared type.
  Rewrite only a tree of strict machine operations and scalar lets. A
  fresh local per parameter and field shares repeated reads. Pick slots
  in declaration order even when reads occur in a different order.
  Reject whole-value uses, unknown calls and conditional projections.
* Validate the complete call before emitting instructions. A saturated
  constructor, including one deferred by the existing lowering, incurs
  no record allocation. Evaluate omitted expressions in their original
  order. Earlier owned operands stay rooted through later evaluations.
  A live immutable local may instead lend selected words. Loading from
  that box moves work to the caller but leaves its lifetime unchanged.
  Raw pointers, mutable references and optional payloads do not satisfy
  the product proof.

A worker can change its field selection without changing its LLVM type.
The resident emitter checks cached worker demands against changed
definitions. Lowering scope and the presence of view proxies are typed
ownership-plan fields included in cache comparison. The
`resident_projection_tracks_changed_slots_and_worker_removal` test
rebuilds one unmodified caller after selecting slots 0/3, then 0/2,
then all fields, then 0/3 again. It checks actual cache hits, compares
cold IR, executes the revisions and verifies that the obsolete worker
disappears. The latency profile checks local fallback.

## Coverage and measurement

The `argument_promotion` and `arity_dispatch` tests share a separate
provider build harness. The promotion fixture checks imported and local
products, renamed definitions, an edited opaque callback, a discarded
field that prints, an escaping record, guarded loads and an aliased
mutable read/write/read. Seed execution checks semantics. Only the
self-hosted pipeline checks emitted worker signatures and use sites.

The first Stage 3 implementation handled patterns. Three clean builds
per variant and 15 randomized samples at five million calls gave
14.392 → 2.122 ns for the eight-field pattern on this shared Linux
x86-64 host. A computed constructor still reached 1.874 ns. The
equivalent named projections retained the original allocation and
byte-identical disassembly. That miss motivated the second implementation.

### Named projection results

Linux x86-64, Clang 20.1.8 at O2, selector baseline `42012f842`
versus the named-field build `b516c6c53`. The two columns of time
measure the same linked binaries with five million calls. The first
round had 15 samples alongside other tests. The repeat verified the
source and executable hashes, then sampled each program 41 times on
CPU 4 without concurrent compiler builds.

| Case | Bytes allocated per call | Text bytes | First ns/call | Repeat ns/call |
| --- | ---: | ---: | ---: | ---: |
| 8 fields | 72 → 0 | 1394 → 1090 | 8.319 → 1.681 | 8.225 → 1.545 |
| 16 fields | 136 → 0 | 1490 → 1090 | 8.290 → 1.556 | 8.242 → 1.509 |
| Named reads | 72 → 0 | 1522 → 1090 | 8.753 → 1.481 | 8.719 → 1.471 |
| Effectful consumer | 72 → 0 | 1442 → 1138 | 9.231 → 3.105 | 9.611 → 2.940 |
| Effect in unused field | 72 → 0 | 1442 → 1138 | 9.825 → 3.370 | 9.709 → 3.321 |
| Conditional read | 72 → 72 | 1442 → 1442 | 8.988 → 8.916 | 8.865 → 8.698 |
| Boxed bridge | 72 → 72 | 1410 → 1426 | 8.569 → 9.976 | 8.702 → 8.850 |
| Manual scalars | 0 → 0 | 1090 → 1090 | 1.884 → 1.813 | 1.798 → 1.749 |

The named loop went from 53 instructions and three calls to 26
instructions and one call. The worker takes three scalar arguments
and performs zero payload loads. All twelve positive cases eliminated
per-iteration allocation, including repeated, reversed and renamed
projections. Branch-only loads in the three conditional controls retained
byte-identical disassembly. All checksums, IO counts and leak checks
passed. Across 18 cases, the median of three-build medians moved from
5235 to 5106 ms. These build times include frontend, backend and linking
under variable host load.

The extra noinline bridge retained all 42 loop instructions. Its worker
loaded offsets 0, 24 and 56 and passed those words to the consumer.
Moving loads alone added 16 bytes of text with no measured speed benefit.
The allocation was still visible one caller further out.

Reproduce this version with the benchmark and repeat script at
`84484f5b6`. The baseline directory must retain the matching provider
object and runtime paths in its manifest.

```sh
taskset -c 4 python3 -B tooling/bench_argument_promotion.py \
  --baseline "$SELECTOR_STAGE" --stage build/bootstrap/stage3 \
  --builds 3 --samples 15 --shuffle-seed 1206 --require-fold \
  --counts 100001 1000001 5000000 --work build/named-paired
taskset -c 4 python3 -B tooling/repeat_argument_promotion.py build/named-paired
```

### Forwarding through wrappers

The remaining allocation in the bridge led to a third implementation.
A direct, saturated, same-module call can transfer a worker's demand
to its caller. The wrapper must take a single product and return a raw
integer. The call must be the only use of that product. Replace the
call with a fresh result binder and require the remaining expression
to consist only of strict scalar operations. This rejects a branch,
a second consumer, capturing the box, effectful work, or an unknown
function. The worker passes incoming scalar registers directly to the
callee's private worker and then evaluates the remaining arithmetic.
It inherits offsets and types only. Local identifiers stay private to
each definition. The analysis rejects cycles and stops after eight
forwarding steps.

The resident cache follows recorded worker dependencies transitively.
Missing units or exhausted traversal bounds force regeneration.
The extended regression changes slots through two unchanged wrappers
and compares a fresh constructor call with a branch that still needs a
live box. The latter must load payload words only inside the selected
arm. The former can pass constants straight to the outer worker. The
test distinguishes changing the meaning of the second scalar register
from removing the worker entirely.

Using the same commands with `bcd6ef7a5` as baseline, the extended
25-case suite at `652082aca`, seed 3206 for the builds and first
timing round, and the same repeat seed 2206 gave these results.

| Case | Object text bytes | First ns/call | Repeat ns/call |
| --- | ---: | ---: | ---: |
| One wrapper | 1426 → 1106 | 9.236 → 3.164 | 9.056 → 3.105 |
| Two wrappers | 1442 → 1122 | 11.512 → 4.043 | 10.615 → 4.031 |
| Reversed fields | 1570 → 1122 | 11.445 → 4.300 | 11.235 → 4.042 |

All three went from 72 bytes per call to zero. Their loops now have
26 instructions and one call. The other 22 linked binaries were
byte-identical across compilers, including the branch, effect, escape,
double-use and unknown-target wrappers. Median clean build time across
the suite was 5066 → 5119 ms. The improvement is attributable to
eliminating the caller's allocation and associated lifetime operations.
