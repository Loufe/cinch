# Allocation contracts on success paths

[CT-197](https://github.com/iand675/cinch/issues/265) adds a test assertion
to the generated-code inspection graph. A whole-worker allocation ban
rejects useful loops that construct a detailed error only on failure. A
test that looks at the back edge alone misses work before the loop,
in imported helpers, and after the last iteration.

## Assertion

Call `no_alloc_on_success(graph, root, exceptional_returns)` with a
worker and the labels of its explicitly permitted exceptional returns.
Those labels are a test author's assertion about semantics. The checker
verifies they are reachable return blocks, requires a reachable ordinary
return, and rejects reentry into the root via calls when exemptions are
in use. In particular a nested invocation could return an error to an
outer caller that then succeeds. A normal loop back edge stays in the
same invocation.

The checker builds a reverse index of the root's reachable control flow.
It starts with the named returns. A predecessor becomes exempt only
after **every** outgoing edge has an exempt destination. It leaves all
other exits, joins reachable on success, and cycles under inspection.
This least fixed point intentionally keeps a loop that might run forever
even if its only possible eventual exit is exceptional. The extra reverse
traversal takes expected linear time and space in reachable blocks and
edges. Graph construction, call traversal and diagnostic rendering are
additional costs.

The invariant is that each exempt block can only reach a named return
along its remaining CFG edges. It holds initially and is preserved by
the predecessor rule. Therefore no path ending in an ordinary return
can cross an exempt block. For every remaining reachable call the
inspector follows its direct target through the graph, including separately
emitted modules. A callee receives no exemptions. Calls from both kinds
of path to the same helper are still checked on the ordinary path.
An unresolved target, indirect call, partial application or recognized
heap allocation fails the assertion with the call path and instruction.

This is a structural check of the emitted LLVM subset supported by the
inspection graph. It relies on the selected root, exit labels, provider
IR and allocator classification. It does not infer which results mean
failure, prove equivalence of programs, inspect machine code after
linking, or count dynamic allocator calls. Stack slots are outside the
contract. Missing evidence can reject a safe program.

## Reproduction

Run `cargo test --manifest-path seed/Cargo.toml --test allocation_contracts`
and `tooling/run-stage-targets.sh --stage 3 allocation_contracts`.
The entry counts down a machine word, flipping a Boolean through an
imported operation. It checks both an ordinary result and a payload
returned on failure. A two-word payload plus the Boolean prevents the
error from becoming an immediate packed value.

| Imported implementation | Execution | Stage 3 success contract |
| --- | --- | --- |
| steps | Returns 0 | Passes |
| wrong | Returns 2 because negation was removed | Passes |
| hidden | Returns 0 | Fails in the imported recursive history builder |

Both frontends execute all three variants with original and renamed
identifiers, and check a synthetic graph covering shared work, multiple
exits, cycles, unknown targets, invalid exemptions and reentry. Only
Stage 3 checks the generated loop contract. The seed can specialize
the constant Boolean inputs into several workers and eliminate the
history allocation. In Stage 3 the test finds the true successor of
the third argument's flag check, independently of allocation, verifies
it has a single incoming edge, and confirms that the unfiltered graph
actually contains the error allocation. A change to this ABI or branch
shape requires revisiting the selector.

## Local evidence

On Darwin arm64, the original and hidden providers produced byte-identical
42,612-byte Stage 3 client IR. The imported definitions differed. With
`CINCH_ALLOC_STATS=1`, the complete program (including its error call)
reported 1 header block for the original and 21 for the hidden variant.
Both leak checks reported zero live blocks. The latter diagnostic reached
the history builder through the public operation and its internal body.

For a separate checker measurement, compile the Rust graph and assertion
with `rustc -O`. Load each module's LLVM text into memory, parse the client,
then extend the graph with the provider. Time that step separately from
calling `no_alloc_on_success` on the parsed graph, including construction
of any diagnostic. On this host the median of 11 batches of 100 evaluations
gave these per-check costs, excluding compilation, file I/O and execution.

| Case | Parse and extend | Check |
| --- | ---: | ---: |
| Original | 266 µs | 12 µs |
| Hidden | 306 µs | 33 µs |
