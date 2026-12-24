# Native binary64 order-zero Bessel
SunSoft's pinned musl v1.2.6 j0/y0, using owned sin/cos/log/fabs/sqrt.
The reentrant-free functions export strong public ELF functions; no
new Bessel float or other orders are claimed. The real two asymptotic
coefficient selectors use a verified range/threshold function. A one-bit
boundary move fails before object emission. Coefficient values, SSE
numeric error, fenv, raw caller ABI, table-pointer correspondence,
and global error bounds are not proved.
Regenerate from the configured reference with
python3 crates/velc-bessel0/regenerate.py MUSL_SRC CONFIGURED_BUILD.

One identical C object with pinned/owned static and one unchanged PIE
against both interpreters produce 480,000 matching result/status/errno
rows per arm. Tested at signed zeros and the y0 pole, NaNs, infinities,
subnormal and huge finite values, coefficient boundaries, root
neighborhoods, all directed modes and independently varied SSE/x87 FP
state; FP traps masked. Original libc-test j0/y0 exit zero in all
arms, with seven and six pinned numerical diagnostics respectively.
These are not silent stock passes. For example j0(0x1.33d152e971b4p+1)
shows a huge ULP-distance around the first root, and a separate huge-x
case shows the known pre-scaled argument-doubling limit.

Independent mpmath 1.3.0 at 170 decimal digits sampled 659 finite domain
points with 2^-60 <= |x| <= 65536: max absolute errors 4.2e-16 (j0) and
4.66e-15 (y0). Among outputs |ideal| >= 1e-12, largest encoding
distances are 7 and 35. Much larger distances occur near the roots.
This is a sampled diagnostic, not global accuracy or correct rounding.
