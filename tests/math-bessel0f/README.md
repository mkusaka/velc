# Native binary32 order-zero Bessel
The pinned musl v1.2.6 SunSoft float conversion is implemented at
binary32 width; the body is not a binary64 Bessel wrapper. Owned sinf,
cosf, fabsf, logf and sqrtf perform every external numerical operation.
It preserves the configured pin's independent raw binary32 band
thresholds. Both actual coefficient-family call sites use the checked
four-way selector. The boundary +1 mutation is rejected before an object
can be emitted. SSE arithmetic, tables and flags, raw ABI, and accuracy
are reviewed and native-tested, not mechanically proved.

480,000 bit/status/errno records per path for the same object static
and identical PIE across pinned and owned providers. Inputs cover signed
zeros, the y0f pole, NaNs, infinities, nonzero subnormals, huge finite
values, table-region edges, first root neighborhoods and varied FP
control/sticky state. Traps masked. Original j0f is silent and y0f
reproduces four original numerical diagnostics, each on all four runs
with rc0. The previous four binary64 function text sections and both
private common sections remain byte-identical.

Independent mpmath 1.3.0 at 170 decimal digits sampled 837 finite domain
points with 2^-60 <= |x| <= 65536. Max absolute errors are 2.98e-7
(j0f) and 5.56e-6 (y0f); among outputs with |ideal| >= 1e-5 the largest
encoding distances sampled are 5 and 6. At roots they can rise to
hundreds of thousands of steps. No correctness-of-rounding or global
error guarantee. Regenerate with:
python3 crates/velc-bessel0/regenerate-float0.py MUSL_SRC CONFIGURED_BUILD
