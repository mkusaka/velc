Owned scalar atan2/log and deliberate SSE2 operand ordering reproduce
pinned catan/catanf. The catanh/catanhf entrypoint proofs cover exactly
the two input and result component permutations, the required sign
flip, and the packed binary32 low/high lanes. Changing either the
actual permutation or the packed result shift is rejected before
object emission. The mathematical formula, floating instructions,
and C99 ABI are native-tested, not proved. Four configurations match 720,000 records each, including
masked exceptions, errno, NaN payload/sign and DAZ/FTZ.

A pole at i yields positive infinite imaginary part; simultaneous
large finite components can yield NaN from Inf/Inf in the unscaled
formula; tiny imaginary inputs can vanish by cancellation. These are
deliberate observed reference behaviors, not global numerical
correctness. Independent 360-digit finite-input samples find
68/48 nonfinite differences for binary64 atanh/atan and 248/215
for binary32 atanh/atan. The finite errors can also be large.
