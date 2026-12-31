# 0100: Compose expm1 and cosh on the direct binary64 branch

**2026-12-31 · Adopted**

The cosh combine certificate takes expm1 as an input. It does not bound
that input's error or show it falls in the combine domain. For finite
binary64 arguments with `2^-26 <= |x| <= 1/4`, sign removal is exact,
`cosh_route` uses the small expm1 combine, and `exp_path64` uses `k=0`
without argument reduction. The source hashes bind the branch guards,
constants, operation order and call from cosh to expm1.

With `h=x*x/2`, `R` the stored polynomial in `h`, `T=3-R*x/2` and
`D=6-x*T`, ideal expm1 computes `F=x+h-x*h*(R-T)/D`. The absolute
coefficient bound gives `0<R<2` and `D>5`. Multiply the Taylor residual
by `D` to cancel the low terms exactly; then use the absolute coefficient
sum at `1/4` and a geometric majorant for the tail beyond degree 16.
The ideal absolute error is at most `2^-60`. Dropping the first polynomial
coefficient violates that bound at `1/4` even after subtracting the tail.

Native AArch64 run 52881034888 passed the exact check and the pinned Gappa
`2^-53` absolute roundoff bound versus `F`; the false Gappa bound was
refused at `2^-26` (0.38 s for the added DAG and its control). The exact
expm1 is between `x` and `x/(1-x)` for this positive x, so the supplied
and exact values both lie in `[0,1]` even after input error. Combining the
`2^-47` evaluation bound with sensitivity `3/8` proves
`2^-47 + 3*(2^-60 + 2^-53)/8 <= 2^-46` absolute cosh error on this branch.
This applies to the modeled round-to-nearest operations, not the correctness
of the compiler, other rounding modes, exception flags or other branches.

Run `python3 -O verification/real-math/kernel-roundoff.py --cosh-input
--out SCRATCH` in the native Gappa environment. The AArch64 numbers
job runs it ([0103](0103-cross-check-gates.md)). Revisit the rest of the expm1 combine domain when the split-ln2
reduction and k=1 reconstruction can be included without loosening the
stated rounding or dispatch premises.
