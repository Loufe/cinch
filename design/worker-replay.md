# Checking specialized loop workers

[CT-200](https://github.com/iand675/cinch/issues/268) checks the loop
transformation at the boundary where partial evaluation publishes a worker.
The compiler checks the original proposal, then checks the reduced clone
and its invocation before committing the call. If reduction loses the
proof, the compiler can use the freshened proposal if it passes the same
checks. If neither passes, specialization skips that transformation.

## Replaying a journal

Use the same compiler, interfaces, source and options in both commands.

```sh
cinch --emit-worker-proofs --interfaces base.cpk Main.cinch workers.json
cinch --replay-worker-proofs --interfaces base.cpk Main.cinch workers.json
```

The audit reconstructs the inputs to both specialization rounds from
checked Core, including instance definitions, family layout and handler
specialization. The normal compilation path leaves the journal disabled.
A schema 1 document contains an ordered array of workers. An empty array
means no covered transformation was selected. Observation fusion has a
separate relation and contributes no entries.

Each row binds the source, proposal, residual worker, invocation and
four operand vectors (fixed, tag, arguments and inputs) as dense Core.
Replay checks the supplied trace against compiler-owned terms and
definitions. It reconstructs the entry call, checks argument order and
recomputes the structural cost of the proposal and residual worker.
A certificate cannot supply its own trusted cost limit. The five counts
cover syntax nodes, constructors, tuples, closures and opaque sites.
They give no bound on dynamic allocations or wall time. This check covers
the specialization step only. It does not certify later lowering or LLVM.

Run the paired benchmark with a previous compiler and a bootstrapped
candidate. The corruption cases check rejection separately from the native
output oracle.

```sh
python3 tooling/bench_worker_proofs.py --stage build/bootstrap/stage3 \
  --baseline-compiler old/cinch --proof-runs 2 --tamper --require-fold \
  --counts 4097 100003 1000001
```

## Local evidence

An independently linked Linux test compiler and the preceding self-hosted
compiler used a common frozen base. All seven native client objects were
byte-identical across the two compilers. Three builds per case gave stable
release IR. These results establish no execution speedup. Some workloads
simplify so far that elapsed time per iteration is below timer resolution.

| Workload | Certified workers | Document bytes |
| --- | ---: | ---: |
| Countdown | 1 | 8,189 |
| Renamed | 1 | 8,207 |
| Early cut | 1 | 8,288 |
| Cursor | 2 | 21,785 |
| Imported | 1 | 8,139 |
| Manual | 0 | 25 |
| Observation fusion | 0 | 25 |

The proof runs separately loaded the source and interfaces twice per
case and reproduced the same document. Median replay time per workload
ranged from 1.7 to 3.4 seconds on a busy host, including compiler startup
and checking. A separate countdown sweep rejected twelve mutations,
including exchanging same-typed operands, editing a literal, raising the
claimed cost limit and changing the source. Rejection left the input file
intact.
