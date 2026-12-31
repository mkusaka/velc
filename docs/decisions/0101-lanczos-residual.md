# 0101: Bound the real direct Lanczos kernel on the positive unit interval

**2026-12-31 · Adopted**

Gappa bounds evaluation of the direct rational but not the approximation
implemented by multiplying it by `exp(-y) * y^(x-1/2)`, with `y = x + GMHALF`.
Check this positive real approximation on [1,2] using only exact binary
coefficients and decimal intervals rounded outward. The executable source
and the Gappa rational graph are pinned separately. Python Decimal's correctly
rounded log and exp are widened by one representable value in each direction.

Reduce log Gamma by eight steps of its exact recurrence, then apply the
six-term log Stirling expansion at `z = x+8`. The first omitted term bounds
the error by `1/(156*9^13)` (NIST DLMF 5.11). Enclose the constant pi by
Machin's identity and alternating arctangent bounds. On 1,024 closed cells,
bound the difference with a quadratic Taylor polynomial and an interval third
derivative. The Stirling tail is added afterward; it is not differentiated.

The absolute log ratio of ideal Lanczos to Gamma is at most 2^-35. Gamma is
at most one on [1,2] by log convexity and its two endpoint values. The bound
`|exp(t)-1| <= 2*|t|` for `|t| <= 1/2` gives absolute error at most 2^-34.
The exact scale increases on this interval and is at most 1/64 (checked at
x=2). Thus including only the rounded rational, with the rest exact, gives
absolute error at most 2^-34 + 2^-27 using the separate Gappa bound of 2^-21.
Removing the leading numerator coefficient violates the log-ratio bound at
x=3/2; the enclosure excludes the bound rather than merely failing to prove it.

Run `python3 -O verification/real-math/lanczos-real.py`; the local 1,024-cell
trial took 13.159 seconds. Native run 52874402814 passed the bound and
negative control in 2.206 s on x86-64 and 5.074 s on AArch64. The AArch64
numbers job runs it beside Gappa ([0103](0103-cross-check-gates.md)). This is
not an end-to-end `tgamma` bound: no rounding proof for the actual exp, pow,
scale, correction or final products, and no negative arguments, other
ranges, rounding modes or exception flags. Compare separately to the sampled
musl evidence from run 52867113023; that comparison is not a proof.
