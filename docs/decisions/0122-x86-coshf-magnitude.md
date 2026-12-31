# 0122: Clear the sign of the x86-64 coshf argument in an XMM register

**2026-12-31 · Adopted**

**Context.** On x86-64 `coshf` took 1.37 to 1.45 times as long as musl
1.2.6 for magnitudes near 87.375 (up to +5.7 ns). There `1/exp(x)` is
subnormal. `expf` alone and the same arithmetic around a direct call were
not slower than musl (run 52931527109).

**Decision.** The magnitude passed on is `x` with its sign cleared by one
`andps`. Before, it went to an integer register for the route test and came
back by `movd`. The route test, the operations, their order and AArch64 are
unchanged. The mask is the same bit operation, so the contracts stay.

**Found.** Medians of 12 paired runs in ns on an AMD EPYC, four placements
of the linked code (run 52982752174):

| Argument | Base | New | musl |
|---|---|---|---|
| 87.375 | 17.3 to 17.6 | 11.4 to 11.5 | 11.8 to 12.0 |
| 87.5 | 17.3 to 17.5 | 11.4 to 11.5 | 11.9 to 12.0 |
| 88, 88.5 | 17.4 to 17.7 | 16.6 to 16.9 | 17.3 to 17.6 |
| 0.5, -0.5 | 5.0 to 5.1 | 4.5 to 4.6 | 4.7 to 4.9 |
| 0.99 to 8.5 | 2.4 to 2.5 | 2.3 to 2.6 | 2.4 to 2.5 |

Runs 52977584913 and 52982182843 agree. Each compared 163,248 results,
flags and errno values in four rounding modes with base and musl: no
difference. All five compared AArch64 objects are identical.

**Losses.** For 0.99 to 8.5 the new code is 0.06 to 0.10 ns faster in three
placements and 0.13 to 0.15 ns slower in the fourth, where it takes 1.06 to
1.07 times musl; the two single-placement runs lost up to 0.17 ns. In the
fourth -90.125 is slower than the base by a similar step, but below musl. The
linked probe grows from 6401 to 6425 bytes of text (musl 3439), for three
bytes of code and the 16-byte mask.

**Not explained.** The disassembly differs only in this instruction and the
mask. Why the `movd` costs about 6 ns only before a subnormal reciprocal is
not known; musl has the same `movd` without that cost.

**Refused.** Another order of the route tests (`051bfbf5`, run 52914433197)
kept 1.385 times musl at 87.375 and lost the leads at -90.125 and 89. A
layout hint (`91258849`, run 52915736687) gave the same objects. Tying the
register of an unrelated conversion (run 52930960018) changed nothing.

**Revisit if** another x86-64 core shows a loss for ordinary arguments in
most placements.
