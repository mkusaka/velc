# Native binary32 sinf/cosf and precision-0 reduction

Rust translations of pinned musl v1.2.6 FreeBSD/SunPro kernels and
precision-0 reducer, not narrowed binary64 sin/cos results. Preserve
LICENSE-SUN and UPSTREAM-SHA256. No host forwarding. Verus verifies the
actual integer range, sign and quadrant routing; actual large mantissa
scaling and checked recomputation budget. Finite exact test evidence
does not prove polynomial error or full SSE behavior.

check.sh and strict.sh use exact pinned musl and compare no-fallback
static plus actual-symbol shared bits, x87/MXCSR flags and preseeded
errno in 2,432,896 observations per linkage. All sampled outputs
match, all four rounding directions and DAZ+FTZ on/off with masked
traps. Verus/ordinary release objects are identical.

The large input scratch bound has an exact independent integer
certificate plus a reviewed radix refinement. See REDUCER-CERTIFICATE.md.
The certificate verifies the literal table used in the Rust executable.
