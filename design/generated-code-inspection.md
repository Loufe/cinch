# Inspecting generated workers

A root-only search misses the cost of a call through an adapter. Searching
the whole file counts unused application stubs. The inspection suite (#266)
checks the direct-call graph reachable from one named worker and records a
path, block and instruction for each finding.

## Running a check

Run `cargo test --manifest-path seed/Cargo.toml --test inspection -- --nocapture`
and `tooling/run-stage-targets.sh --stage 3 inspection`. To add a check, load
`seed/tests/common/inspection.rs` with a Rust path attribute in the test
target, alongside `mod common`. Pass the entry and its reachable modules from
`cinch_corpus::project_files` to `inspection::run`. Check the returned exit
status and stdout independently from `graph.inspect(root)`.

The harness builds and runs one project with the selected frontend and the
usual heap and leak checks. The Stage 3 module driver builds providers as
objects and compiles the consumer against their interfaces. The checker reads
the consumer LLVM and each provider's `unit.ll` from that invocation before
cleanup. Missing files fail the check. This is Cinch release output before
Clang optimization and linking. Seed emits a single IR file for this build
and can inline both providers. Only Stage 3 exercises the object boundary.

Choose the actual computation as root. The fixture starts at the IO body
after startup and forcing, since following a pointer passed to a runtime
driver requires a separate argument about its target. The names returned by
`graph.names()` prefix private and internal symbols with the module index
in brackets, starting with the consumer at zero. Public names use decoded
LLVM spelling.

## What the check establishes

For the one-instruction-per-line LLVM subset emitted here, the graph starts
at the first block of the root. It follows every branch and switch successor,
and every defined direct callee from those blocks. Local definitions resolve
within the calling module before public lookup. By induction on path length,
each reachable block and direct callee enters the worklist. Each visited
function and block has a fixed set of outgoing edges, so revisiting it cannot
add new destinations. Cycles terminate. Unreachable definitions, dead blocks
and function addresses passed as arguments add no edges.

* `Allocation` marks an explicit allocator or generated allocation helper.
* `Partial` marks generic application machinery that can support partial
  application. A saturated dynamic call can use the same machinery.
* `Indirect` marks an unresolved function pointer call.
* `External` marks an otherwise unclassified call without a definition in
  the inspected modules. Review every allowed boundary. The fixture permits,
  for example, the runtime's boxed natural addition, which can allocate.

The absence of findings of a kind establishes a structural property of that
graph. It says nothing about costs behind unresolved calls, actual path
frequency, stack usage, or final machine instructions. The checker assumes
valid Cinch-generated IR in its current formatting. It rejects missing roots,
unknown branch targets, conflicting definitions and unsupported terminators.
It does not implement a general LLVM reader, resolve aliases, or infer callback
targets. A change to emitted syntax or allocator conventions needs matching
coverage. `inspect_where` prunes calls and successors from excluded blocks,
so a caller must justify every exclusion separately. `reenters` checks only
direct calls back to the root, including calls through helpers.

## Independent controls

The client compares the result for 7 against 10. The normal adapter adds
three once. The wrong adapter applies that step twice. The hidden adapter
adds the same three through a partially applied function returned by another
module. Both the ordinary and renamed hidden cases exercise the same check.

| Adapter | Exit | Stage 3 reachable explicit costs | Seed reachable explicit costs |
| --- | --- | --- | --- |
| Ordinary, with unused closure factory | 0 | None | None |
| Wrong computation | 1 | None | None |
| Hidden closure, either spelling | 0 | Allocation, generic apply, indirect call | None |

Stage 3 retains the unused factory even for the ordinary client. Inspecting it
directly must find the allocation. In the hidden cases the path must also
reach that factory from the client. If a future optimization removes the
closure, update the negative control to keep exercising a real residual cost.
These checks observe the emitted program without changing evaluation order,
ownership or fallback behavior. The result check covers this input only.
