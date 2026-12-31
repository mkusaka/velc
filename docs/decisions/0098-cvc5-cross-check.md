# 0098: Count raw cvc5 replies in the pinned Verus build

**2026-12-31 · Adopted**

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
incomplete Z3 scope, a recognized heading without a name, a check before any
heading, unmatched submissions, or zero supported functions fails the run. A
heading that is lost after a valid one is not noticed: its checks count for the
function before it.

| Run and CPU | cvc5 UNSAT / its own submitted primary checks | Functions with raw evidence / Z3 inventory | Wall |
|---|---:|---:|---:|
| 52864043516 x86-64 | 4,587 / 4,613 | 2,683 / 4,729 (106 units) | 976.8 s |
| 52863959735 AArch64 | 3,351 / 3,383 | 1,508 / 4,530 (100 units) | 1,625.8 s |

These historical sweeps used four workers at `8e79a34a`; no incomplete Z3 scopes, primary
SAT replies or trace errors were observed. Non-UNSAT raw replies: x86-64
13 no reply, 11 timeout, 2 incomplete; AArch64 28 no reply, 2 timeout,
2 incomplete. Of 2,046 x86-64 and 3,022 AArch64 function gaps, respectively
2,041 and 3,020 lack a passing receipt from a timed-out unit. Other reasons
are listed per function in `differences.tsv` (also printed in the run logs
from the `reason\tunit\tfunction\tdef-path\tmode` header). A logged query
can finish before the rest of its unit and is still counted in the raw tally.
Run 52913394960 at `7565babe` observed no project SAT or trace errors.
On x86-64, cvc5 answered UNSAT to 4,711/4,738 submitted checks and
2,842/4,794 functions had evidence in both encodings (106 units, 854.6 s).
On Arm, cvc5 answered UNSAT to 3,179/3,212; 1,334/3,986 functions had
both kinds of evidence (1,724.4 s). Both `stdio` invocations timed out at
120 seconds. The Arm run failed: its 3,986 functions are from 99 captured
baseline scopes, not the entire target. Its raw tally includes 23 UNSAT
replies from `stdio` before the cutoff.

Both solvers emit raw UNSAT for an isolated bit-vector copy and raw SAT for
its flipped postcondition at the intended diagnostic. A synthetic transcript
retains a named UNSAT but must refuse a following unnamed UNKNOWN.
The quantified bad-copy control gave UNKNOWN, not SAT. In 52866854750,
x86-64 `core` had 512/515 raw UNSAT replies but 0/431 supported functions,
so the run failed. In the isolated Arm `stdio` retry on land-102 (52918659810),
Z3 completed, cvc5 timed out with 23/24 raw UNSAT and 0/609 supported
functions, and the run failed. Do not add that denominator to the older
sweep or infer UNSAT from runs that counted only timing receipts. The historical
`pleval runtime velc-c` run 52868704696 at `38427390` gave raw cvc5 UNSAT
143/143 and 145/145, with evidence in both encodings for 135/135 x86-64
and 137/137 AArch64 functions (37.6 s and 78.6 s including setup).

Keep on demand: `python3 verification/solver-cross.py --verus VERUS_DIR
--out SCRATCH [UNIT ...]`. Revisit a cheap, matched-query gate only if the
same encoding, obligations and quantifier settings can be pinned and checked
within the CI budget. This does not validate assumptions or LLVM lowering.
