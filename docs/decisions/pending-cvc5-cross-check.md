# Count raw cvc5 replies in the pinned Verus build

The native Verus cvc5 backend changes the SMT encoding, including its
partial-order axioms. These are two runs of the Verus source obligations,
not literal replay of the same SMT queries. Use cvc5 1.3.4 from the pinned
Verus release's tool manifest (modified BSD and bundled dependency notices).
Both Linux static archive hashes are enforced before fresh extraction; a
corrupt package was refused. The comparison passes emit no objects, but the
normal verifier seals and compiles the scratch dependencies first.

Count the first check of each primary function-body, termination and API
safety query. Count the submitted transcript frame even when the reply is
missing; retain earlier replies in a timed-out trace. Do not count diagnostic
or recommends queries. A function has raw evidence in both encodings only
with a passing receipt and observed primary UNSAT in each; every observed
primary check for that function must be UNSAT. This is not a match of SMT
obligations, proof lowering, or imported seals. Missing evidence is not a
negative result. Any observed project SAT (including a diagnostic check),
incomplete Z3 scope, malformed trace attribution, or zero raw-supported
project functions fails the run.

| Run and CPU | cvc5 UNSAT / its own submitted primary checks | Functions with raw evidence / Z3 inventory | Wall |
|---|---:|---:|---:|
| 52864043516 x86-64 | 4,587 / 4,613 | 2,683 / 4,729 (106 units) | 976.8 s |
| 52863959735 AArch64 | 3,351 / 3,383 | 1,508 / 4,530 (100 units) | 1,625.8 s |
| 52913394960 x86-64 | 4,711 / 4,738 | 2,842 / 4,794 (106 units) | 854.6 s |
| 52913394960 AArch64 (failed) | 3,179 / 3,212 | 1,334 / 3,986 in captured scopes | 1,724.4 s |

The first two sweeps used four workers at `8e79a34a`; no incomplete Z3 scopes, primary
SAT replies or trace errors were observed. Non-UNSAT raw replies: x86-64
13 no reply, 11 timeout, 2 incomplete; AArch64 28 no reply, 2 timeout,
2 incomplete. Of 2,046 x86-64 and 3,022 AArch64 function gaps, respectively
2,041 and 3,020 lack a passing receipt from a timed-out unit. Other reasons
are listed per function in `differences.tsv` (also printed in the run logs
from the `reason\tunit\tfunction\tdef-path\tmode` header). A logged query
can finish before the rest of its unit and is still counted in the raw tally.
The new run at `7565babe` observed no project SAT or trace errors. On Arm
both `stdio` invocations hit the 120-second wall budget: the 3,986 functions
are from 99 baseline scopes, not the whole target. The command rightly
failed, while preserving cvc5's 23 UNSAT replies from that timed-out unit.

Both solvers emit raw UNSAT for an isolated bit-vector copy and raw SAT for
its flipped postcondition at the intended diagnostic. The normal quantified
encoding of the bad-copy control gave cvc5 unknown and is not a SAT control.
Run 52866854750 selected only x86-64 `core`; controls passed and 512/515 raw
checks were UNSAT, but zero of 431 project functions met the evidence rule,
so it failed. The earlier timing-receipt-only runs are superseded: those
numbers cannot establish raw UNSAT or absence of SAT. On the integration
base, `pleval runtime velc-c` in 52868704696 gave raw cvc5 UNSAT 143/143
and 145/145, with raw evidence in both encodings for 135/135 x86-64 and
137/137 AArch64 functions (37.6 s and 78.6 s including setup).

Keep on demand: `python3 verification/solver-cross.py --verus VERUS_DIR
--out SCRATCH [UNIT ...]`. Revisit a cheap, matched-query gate only if the
same encoding, obligations and quantifier settings can be pinned and checked
within the CI budget. This does not validate assumptions or LLVM lowering.
