# Which generic workers can share code?

[CT-207](https://github.com/iand675/cinch/issues/275) and
[CT-208](https://github.com/iand675/cinch/issues/276) concern two different
places that can duplicate a function. In both, first identify the original
definition. A match between two unrelated functions' argument widths gives
no evidence about the operations they perform.

## Existing representation sharing

The ordinary backend already erases nominal identity. For example, an
ordinary generic choice between two values can use one object worker for
distinct records, strings and closures. Its other workers distinguish raw
words, tagged numbers and wide scalars. Value layouts have size and alignment
classes. Regions, effects, rows, propositions and certain value indices have
no corresponding runtime class slot. See `source-scheme-classes` in
`runtime-ir/plan` and the generic identity tests in `bootstrap_runtime_ir`.

Merging every 64-bit class would break reference counting. The choice
function in `shape_sharing` drops the unchosen argument. Its raw version
needs no drop, its object version drops a pointer, and its tagged version
must distinguish immediates. The same test passes an unknown closure across
an object boundary, replaces the provider's static callback with a capturing
one, and checks distinct dictionary operations on same-layout records.

## Irrelevant class slots

A direct call to a worker taking `Parcel tag a` can still request different
workers for different classes of `tag`, even when `Parcel` stores only an
`a`. In `runtime-ir/phantom`, prove that changing a particular class cannot
change this worker. Look for its bound ID in the scheme and its opened rigid
ID in the body. Under a regular uniform data application the corresponding
formal must be absent from every constructor field. Check the actuals of
constructor patterns, the instantiated constructor types, the fields, all
branches, nested type arguments and evidence. A recursive reference can
forward the slot unchanged. Passing it as a different generic argument
keeps it live. Unsupported syntax fails closed.

Use the raw class in the proven position of a complete ordinary call. This
preserves the alignment of the class vector with the definition openings.
It changes no runtime value, evaluation order, lifetime or dictionary slot.
Keep value operations, dictionary methods, partial and staged calls,
source tracing and local lowering on their existing paths. Externally
requested roots and closure entry points keep their published symbols.
The decision uses checked bodies available to lowering. An opaque import
without a worker body offers no such proof.

## Type families

Family specialization runs earlier. The actuals that reduce a type family
must be known before computing its layout. Even two tags of the same word
class can select different equations. On a new complete request, compare
against up to eight representatives for that definition. Apply both
substitutions to each annotation transformed by `specialize-def-with`,
including nested callee actuals, dictionaries, local schemes, patterns,
effect rows and proof operands. Compare normalized types structurally
within a closed fragment. Each removed binder must be accounted for and
no opening can survive. The only exceptional call is an ordinary self
reference forwarding every original type parameter in place. Its function
type must still match. When rewritten it selects the same representative
by construction. Other nested calls must agree on their arguments as well.

Equal annotations give the same specialized Core operations because the
original definition is the same. In particular no type-printer equality
is used as evidence for merging different requests. Retain the existing
exact-request memo and specialized symbol convention. Partial requests,
unsupported comparisons and comparison budget misses use the original
path. Instance specialization itself remains separate.

An edit can change the first matching representative and hence the symbol
referenced by an unchanged caller. The resident compiler follows reverse
dependencies from generated definitions and excludes affected workers
from both the incoming and outgoing cache. Independent named workers
remain reusable. Generated instances and cached method versions still
disable this reuse because their hidden dispatch edges can cross the
boundary. The whole-program unchanged-input shortcut still applies.
The stream regression changes the first caller and restores it, comparing
against independent cold emissions. Ordinary generic calls also check
recorded dependencies on dirty generic workers.

## Interface boundary

A separate import exposed an independent failure. The self-hosted exporter
records a resolved nominal with kind `type_family` and places equations in
`exports.type_families`. The reader previously rejected that kind before
checking the equations. Accept the reference in the Stage 3 and bootstrap
contract validators with null constructors and refinement, and no usage
table. The object-server test compiles a client with the source removed,
replaces an equation with an incompatible result, and restores it. Only
the middle request must fail. A second import failure involved promoted constructors
in formal types. The exporter now includes the defining parent nominal
and deduplicates it when several constructors or the parent are also
mentioned. The family layout diagnostics use decoded source names.
The Rust seed has its own interface format
and does not implement this optimization.

## Results

On Linux x86-64 with Clang 20.1.8, compare the Stage 3 compiler at
`40f87c6c0` with the integrated compiler at `daeda089f`. Both used the
same base interface bytes. Build the imported provider separately, remove
its source and use the standard object protocol for the client. The
family definitions are in the client for these comparisons because the
old compiler rejects the imported family contract. The object server
regression covers that import independently.

Each cell shows baseline → candidate. The instruction counts and text
bytes cover the client object. LLVM sizes are optimized IR bytes. The
timing column gives median ns per callback at 1,000,001 calls, 41 samples
shuffled with seed 207 after two warmup rounds on CPU 4. Each side
repeated the client build five times. Each emitted identical IR across
its repeats. Checksums, effect counts, leak checks and allocation totals
agreed. A preceding three-build run with 15 samples reproduced all code
size results while the bootstrap was running.

| Case | Workers | LLVM bytes | Instructions | Text bytes | ns/call |
|---|---:|---:|---:|---:|---:|
| Phantom projection | 3 → 1 | 24,106 → 24,106 | 386 → 386 | 1,442 → 1,442 | 18.606 → 17.931 |
| Live raw and boxed fields | 4 → 2 | 25,005 → 25,005 | 390 → 390 | 1,490 → 1,490 | 27.163 → 26.532 |
| 48 arithmetic rounds | 3 → 1 | 35,850 → 28,773 | 748 → 584 | 2,866 → 2,210 | 44.380 → 44.457 |
| Recursive family | 4 → 1 | 30,677 → 23,830 | 420 → 336 | 1,490 → 1,250 | 1.034 → 1.026 |
| Family with boxed alternative | 4 → 2 | 31,798 → 27,232 | 472 → 416 | 1,682 → 1,522 | 6.852 → 6.357 |

LLVM already inlines the tiny projections. Eight of the twelve linked
pairs were byte-identical, including the renamed, nominal and dictionary
controls. In the larger arithmetic case the old optimizer inlined two
single-use copies, retaining three arithmetic chains in machine code.
Sharing eliminated 96 optimized multiplies. The arithmetic and recursive
family candidate binaries each matched their manually shared controls
byte for byte. The mixed family kept the boxed worker and its drop.
The simple family and arithmetic timings fall within run variation.
The mixed family showed a modest improvement again at 2,000,001 calls
(6.618 → 6.114 ns, 15 samples). These results support smaller programs
when specialized copies survive LLVM. A census of the compiler's own
module IR found no reduction in ordinary worker counts per existing
definition, counting unsuffixed helper-free `.r[0123]+` definitions.

| Median client build, ms | Resident | Fresh process |
|---|---:|---:|
| Phantom projection | 1,348 → 1,314 | 3,329 → 3,689 |
| 48 arithmetic rounds | 1,740 → 1,976 | 3,732 → 3,746 |
| Recursive family | 897 → 1,241 | 3,624 → 3,563 |
| Family with boxed alternative | 920 → 1,003 | 3,543 → 3,578 |

Build times include IR emission, Clang and linking. Fresh builds include
starting and stopping the compiler for each client. Neither includes
creating the common provider. Several resident medians regressed and
the fresh projection was slower. These timings varied substantially,
including for unchanged controls. No build-time benefit is established.

After the cache and export fixes, the Stage 3 compiler at `abe3e41c5`
repeated all twelve cases with two builds and nine samples each. The
raw and optimized IR, objects, executables and allocation checks matched
the measured candidate for every case. The family edit test reused the
independent worker on both edits. All five family layout cases passed,
including two package tests that exercise the Rust seed directly.

## Reproduction

Keep an independent baseline checkout with its Stage 3 artifacts and
library provider intact. Build the candidate with the normal fixed-point
check. Use the same Rust toolchain for the bootstrap library and the
small layer-delta helper. Pick an available CPU on other hosts.

```sh
cargo build --offline --release --manifest-path tools/cinch-bootstrap/Cargo.toml
baseline=/path/to/baseline/build/bootstrap/stage3
taskset -c 4 python3 tooling/bench_shape_sharing.py --baseline "$baseline" \
  --work build/shape-final --builds 5 --samples 41 --shuffle-seed 207 \
  --counts 100001 1000001 --require-fold
taskset -c 4 python3 tooling/bench_shape_sharing.py --baseline "$baseline" \
  --work build/shape-fresh --builds 5 --samples 15 --shuffle-seed 207 \
  --case heavy --case family --case family-live --case phantom \
  --fresh-client --counts 100001 2000001 --require-fold
tooling/run-stage-targets.sh --stage 3 --out build/test-shape shape_sharing
cargo test --manifest-path tools/cinch-tooling/Cargo.toml --test parallel_incremental resident_family
cargo test --manifest-path tools/cinch-bootstrap/Cargo.toml --test serve_object_tests resolved_family
```
