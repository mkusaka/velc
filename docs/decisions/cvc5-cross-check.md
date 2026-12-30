# Keep the cvc5 sweep on demand, not in every build

Verus uses Z3 in the release checks. The pinned Verus `0.2026.12.27.fb52791`
also has `-V cvc5`, which selects its cvc5 SMT-LIB encoding. This trial uses
that route, not a hand-written translation of the Rust contracts. The wrapper
fetches the Verus-compatible cvc5 1.3.4 static package for the runner, checks
its SHA-256, and runs it from a fresh extraction. cvc5 is modified BSD with
bundled dependency notices. It is an external tool, not linked into velc.

The sweep uses the default configuration per native Linux target. Lower-crate
imports are sealed by the ordinary verifier and shared between passes. Counts
are unit-qualified Verus function receipts, not VC counts, C ABI symbols or
both CPUs combined. An incomplete cvc5 unit without usable receipts does not
confirm any of that unit's functions. The enclosing wall budget is 120 seconds
per solver invocation; both solvers also have their normal internal limits.

| Run | x86-64 | AArch64 |
|---|---:|---:|
| 52849323123, normal output | 2,977 / 4,729 in 106 units; 841.1 s | 1,401 / 4,530 in 100 units; 1,621.6 s |
| 52853540899 / 52856091407, SMT traces | 2,842 / 4,729; 866.9 s | 1,401 / 4,530; 1,655.8 s |

All four sweeps used four workers. Z3 verified the baseline scopes; both
solvers proved a copy and refused a bit-flip mutant at its postcondition.
Refusal is not enough to call a query SAT: the trace run reads the actual reply.
The trace costs and runner variation can change what fits in a wall budget.

| Trace gap reason | x86-64 | AArch64 |
|---|---:|---:|
| In a unit that hit the wall budget | 1,880 | 3,128 |
| Query timeout in another unit | 5 | 1 |
| Incomplete / unsupported query in another unit | 2 | 0 |
| Actual SAT reply | 0 | 0 |

The per-function lists are the `reason / unconfirmed by / unit / function`
sections in the two trace run logs, sorted by reason. The AArch64 job also
supplies `differences.tsv` in its artifact. To recover either list from a log:

```sh
gh run view RUN --log | awk -F '\t' -v OFS='\t' \
  '$4=="cvc5" || $4=="z3" {sub(/^[^ ]+ /,"",$3); print $3,$4,$5,$6,$7,$8}'
```

A unit timeout means a missing receipt, not that each named function hit a
query limit or failed a proof.
None of the baseline passes contains a cvc5-only confirmed function.

Use `python3 verification/solver-cross.py --verus VERUS_DIR --out SCRATCH`
on demand. Append units such as `pleval runtime velc-c` for a short comparison.
Do not gate every build with the full sweep: it exceeds five minutes on both
CPUs and is dominated by incomplete scopes. Revisit with a stable cheaper
budget or incremental receipts that can retain results from timed-out units.
This does not independently check Verus's source-to-VC lowering, trusted
contracts, imported seals, or LLVM.

The self-pinning wrapper passed run 52860742582 at
`0e8773932d868c5955f5f38ea10faf990112fb197068a3bff2c5a6177ac73d37` on those
three short units: 135/135 in 26.4 s on x86-64 and 137/137 in 82.8 s on AArch64,
including setup. A deliberately corrupt package was refused before extraction.
