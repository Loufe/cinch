# Checking a lowered handler boundary

The worker simulations in `compiler/cinch/partial-eval/simulation.cinch` and
`seed/src/simplify/simulation.rs` compare symbolic Core results, opaque calls
and reconstructed back edges. Physical frame drops and evidence stack slots
appear later. The source verifier in `compiler/cinch/tv` has its own memory
model and proof obligations. This inspection check compares **two emitted
versions of the same entry** after lowering, independently of those proofs.

Run `cargo test --manifest-path seed/Cargo.toml --test transition_relation -- --nocapture`
and `tooling/run-stage-targets.sh --stage 3 transition_relation`.
Set `CINCH_TRANSITION_OPT` to a matching LLVM `opt` executable to run promotion
(`-passes=mem2reg`) and verify every mutated module. The default folds an
unconditional edge in the emitted control flow. Both runs compile and execute
the original project and a renamed variant with leak checking. The Stage 3
module driver builds the imported module separately. Mutants are inspected
only. To compare saved modules directly, run
`python3 tooling/validate_handler_transition.py SYMBOL before.ll after.ll`.

## Relation

The input is a unary word entry with a single direct handler, a two-slot
table of static closures, one opaque body invocation and an optional tail
return clause. The checker interprets actual instructions in each reachable
block. The entry symbol selects the function. Runtime ABI operations supply
the rules for prompts, ownership and status. User calls remain opaque.

Start both executions with the same arbitrary input. Pair objects by first
exposure and compare ordered calls, arguments, prompt stack, live fields,
local reference counts and final result. Each body reply is an arbitrary
shared word. Explore every yielding status from `seed/runtime/src/effects.rs`
(normal, abort and capture). Popping a prompt preserves that status. Rehandling
records the transfer to the runtime before the local owner is released.

The argument is induction along each acyclic path. Stack loads and phi nodes
read the reaching value on that path. Branches require a known condition,
so all admitted inputs for a fixed status take the same edge. An observable
step must match the next event and the related state on the other side.
Equal opaque calls in equal contexts may share their replies. Private local
steps can differ between events. Releasing a dead frame, destroying a table
under a live prompt or returning with outstanding local ownership fails the
check independently of result equality.

| Mutation of emitted code | Semantic check | Extra payload |
| --- | --- | --- |
| Fold an edge or promote stack slots | Pass | 0 |
| Repeat a table drop, preserve every return operand | Reject dead owner | Unchecked |
| Replace one closure, change a prompt label or change a result | Reject differing observations | Unchecked |
| Introduce a reachable cycle | Unsupported | Unchecked |
| Build and immediately drop a private copy | Pass | +16 bytes on every path, reject budget |

The cost check counts only explicit table payload bytes in the selected
entry. It excludes headers, opaque callees, runtime internals, allocator
failure and address observability. The test reports median wall time over
nine comparisons, including parsing and both executions for all three
statuses. Compilation, LLVM passes and mutation generation are outside it.

Assume well-formed 64-bit Cinch IR, unchanged ABI, metadata preconditions,
static objects and callee semantics. Opaque operations preserve the prompt
protocol. The relation tracks local table ownership and observes payload RC
calls. It does not derive ownership of arbitrary payloads, validate dynamic
dispatch, follow escaped continuations or prove recursive bodies. Unknown
reachable instructions, data-dependent branches and cycles reject validation.
The check runs outside the optimizer and grants no new rewrite permissions.
