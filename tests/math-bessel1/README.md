# Native binary64 order-one Bessel
Pinned musl v1.2.6 SunSoft j1/y1 operation order, with owned sin, cos, fabs,
log and sqrt. No other order or precision is added. The original j0 and
y0 text and shared zeroth-order routine remain byte-identical. Shared
Verus coefficient band selector is called from both real order-one table
dispatch sites, with no duplicate coefficient implementation. A separate
checked helper preserves all non-sign bits and toggles the sign iff the
large-argument caller requests it, before scaling (not after an already
rounded output). Final floating arithmetic, SSE environment, C ABI,
physical table-pointer selection and polynomial error are native-tested
or reviewed, not mechanically proved.

480,000 raw binary64 result, errno and FP state comparisons per arm for
one C object and identical PIE across owned and pinned providers. Includes
both signed zeros, y1 pole/extreme tiny and negative input, subnormals,
NaN payloads, huge finite values, polynomial boundaries, first root
neighbors, four rounding modes and varied x87/SSE state. Traps masked.
Stock j1.c/y1.c are silent with rc0 in all four routes; both actual ELF
names are strong default-visible function definitions.

Independent mpmath 1.3.0 at 170 decimal digits sampled 688 points with
2^-60 <= |x| <= 65536 in each function's real finite domain. For j1, max
absolute error is 4.11e-16. For y1 it is 3.99 close to the pole, where
the result itself is large; among outputs with |ideal| >= 1e-12 there are
at most 12 encoding steps seen, while near roots distances can exceed
10^15 steps even when absolute errors there are small. No correct-rounding
or general error bound.

Regenerate with python3 crates/velc-bessel0/regenerate-first.py MUSL_SRC BUILD.
