# Use musl's floating ring as the general-path design

**State:** passed the size screen; speed and proof work remain. The
experiment is not a release or a claim of complete musl parity.

On `9b603498`, a run-only x86-64 build substitutes the pinned musl
1.2.6 `floatscan.c` algorithm through bounded text and scanner adapters.
It has one 2,048-cell base-10^9 workspace and one x87 decimal rounder
shared with the pre-collected scanf limbs. The old binary80 and
binary32/64 implementations are absent from these measured archive
links. A one-word decimal front uses the existing scaled normal kernel.

Run 53127684017 measured GNU text bytes: `fscanf` 68,956 → 43,232,
`sscanf` 63,172 → 37,469, `strtod` 20,909 → 13,444, and `strtold`
27,124 → 8,804. The first two reductions (25,724/25,703 B) pass the
20 KB screen. The compiler reported an 8,304 B `decfloat` frame, 176 B
for its rounder and 144 B for the dispatcher, not a whole-call stack bound.
The first diagnostic attempt emitted a panic through iterator length
(53126222755); checked loads fixed it. The next run linked but failed the
long decimal assertion (53126743458): the whitespace adapter evaluated
its read expression twice. The fixed adapter evaluated it once.

All 18 timing inputs agreed before measurement. The frequent cases were
within the main gate, but long decimal `strtod` took 1.257 times musl,
`strtod` subnormal 1.459, and hexadecimal `strtold` 2.868. Do not equate
reuse of the algorithm with equal speed: the bounded cursor, the narrow
fast-path rejection and the tokenizer before scanf still impose costs.

**Proof scope.** The draft is not a replacement for the live checks of
binary limb ratios, compact admission and canonical scaling, x87 input
images, wide projection, lexical boundaries or rounding. Start on the
existing ring operations, preserving their exact local obligations.
The tail test distinguishes an exact one-half cell from one followed
by later cells. Proving it at a supplied ring position does not prove
that normalization produced the right position or discarded tail.

**Policy.** Keep `velc_fp_exact_ieee` and its existing controls in their
separate build. The default production path still needs explicit
preservation of M27 (one hex rounding), M105–M107 (range reporting), and
the current x87 exception and precision-control policy. The diagnostic
uses the unmodified upstream policy and is not evidence for those deltas.
