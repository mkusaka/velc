# 0123: Keep the tail of erff and erfcf apart and load its coefficients in pairs

**2027-01-01 · Adopted**

**Context.** Of 17 scalar functions of the exponential, logarithm, error,
gamma and hyperbolic families, measured against musl 1.2.6 on both CPUs (run
52977584913), `erfcf` on AArch64 had the largest steady distance: 1.16 to
1.17 times musl, 1.4 to 1.5 ns, for 0.5, -0.5 and 2^-30.

**Reason.** The tail with its two calls of `expf` was inlined, so on
AArch64 every path, even `1 - x`, saved and restored seven registers; musl calls a
separate `erfc2`. AArch64 also built each coefficient with two integer
moves and a transfer.

**Decision.** `tail32` is one function for `erff` and `erfcf` on both CPUs.
The coefficients of each polynomial pair are one table; on AArch64 they are
loaded in pairs from one address. Sums and products take the running value
as the first operand, which saves copies on x86-64. The coefficients and the
order of evaluation are unchanged; only the operands of commutative
operations are swapped, and a coefficient is never a NaN.

**Found.** Medians of 12 paired runs, two placements each (run 52986923015),
as times of musl:

| Case | AArch64 base | AArch64 new | x86-64 base | x86-64 new |
|---|---|---|---|---|
| `erfcf` 0.5, -0.5, 2^-30 | 1.15 to 1.17 | 0.93 to 0.95 | 1.31 to 1.34 | 1.28 to 1.29 |
| `erfcf` 0.99, 1.01 | 1.03 | 0.89 to 0.90 | 1.17 to 1.18 | 1.14 to 1.15 |
| `erfcf` 3.125, 8.5 | 1.02 | 0.99 | 1.07 to 1.08 | 1.07 to 1.08 |
| `erff` 0.5, -0.5 | 1.13 | 0.86 to 0.89 | 1.25 to 1.27 | 1.22 to 1.25 |

Each CPU compared 163,012 results, flags and errno values in four rounding
modes per function with base and musl: no difference. `erf.o` shrinks from
6516 to 5040 bytes on AArch64 and from 9292 to 7839 on x86-64.

**Left on x86-64.** The central range stays 0.6 to 0.8 ns behind musl on
this machine and 0.2 ns on a faster one. musl adds and multiplies directly
from memory; the register-only operation wrappers load each coefficient
first. A memory operand would be a new unsafe wrapper, which this gain does
not pay for.

**Left on AArch64.** `erfcf` at 87.375 and -90.125 stays at up to 1.13 and
1.29 times musl (0.3 and 0.7 ns).

**Refused.** Moving only the tail out (run 52979729643) gained 0.3 to 0.4 ns
in the central range on AArch64 but lost 0.4 to 0.7 ns in the tail.

**Revisit if** the x86-64 wrappers get memory operands for another reason.
