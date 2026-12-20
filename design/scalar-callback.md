# Scalar callbacks on exclusive branches

A proper prefix of a known function saves arguments without entering its
body. Suppose a strict binding supplies the same prefix to both arms of
a conditional, the guard never reads it, and one arm calls it exactly
once at full arity. Bind the saved arguments in order at the original
point. On the exact arm pass those words directly to the worker. On the
other arm reconstruct the original binding from the saved words.

The guard and the suffix execute at their original positions. Exclusivity
prevents two live copies. On the strict arm the call sees the same saved
values followed by the same arguments. On the remaining arm the closure
has the original identity throughout that arm, including repeated uses.
The closure itself was unobservable before the branch. Ordinary ownership
lowering sees the saved words as live across the guard and transfers or
copies them at their actual uses. This argument assumes the existing
proper-prefix ABI and observable behavior excluding allocation failure.
It is an equational argument, not a mechanized compiler proof.

The self-hosted rule uses the existing monomorphic imported worker,
pure spine and unrestricted arrow checks. It only looks through strict
lets on the consuming arm. Seed uses its existing direct application
merger on known arities, restricting the new split to captured locals or scalar literals
with one use per arm, no quotation or join use. Neither rule claims that
a callback passed to an unknown function is safe to scalarize.

## Regression

Run the scalar_callback target on seed and Stage 3. The loop advances
two distinct captures by one and two, respectively. All 32 ordinary calls
contribute to a checked sum. On a stop at step 31, the callback outlives
the worker and is called twice with distinct arguments. A separate
variant can publish on either arm and must retain the environment.
The Stage 3 test checks both backedge stores, direct argument order,
absence of a closure frame and stack allocation sites against the explicit
loop. LLVM promotes the loop slots to two independent phi nodes.

## Darwin ARM64 measurements

On the CT-067 compiler and the CT-011 parent the ordinary Stage 3
run allocated 32 managed blocks (1,536 bytes) versus zero in the
explicit loop. After splitting, ordinary runs allocate zero managed
blocks and a saved callback costs two blocks (64 bytes including Some)
on both spellings. Seed matches its explicit loop at zero and one
(24 bytes), respectively. These counts exclude process initialization.

For the separately packed Stage 3 loop, clang -O2 produces two loop
phis initialized to tagged words 7 and 15 and passed directly to the
imported worker. The generated and explicit ARM64 loops both reserve
96 bytes in their prologue and use a temporary 16-byte argument area
when publishing. The ordinary backedge has no dynamic stack adjustment.
These are worker measurements, not whole-process stack peaks.
