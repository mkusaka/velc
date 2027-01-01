# Near-minimum binary80 decimal rounding under masked x87 PC24/53

The target covers just the two normalized exponents adjacent to the
minimum binary80 normal: e = −16383 and e = −16382 (decimal position
−4931). It requires the default pinned-musl policy, masked x87 PC24/53,
nonzero normalized coefficient, a nonzero classified residual, up to
320 retained digits, no clipped-digit sticky bit, and at most 4096
consumed units. Deeper/above-adjacent, nondecimal, unmasked, PC64, and the
alternative exact-IEEE profile stay on their prior route.

The original nearest-minimum reproducible token ending in …752603e−4932
is slightly **above** LDBL_MIN (which begins …752602598079e−4932).
For pinned PC24/downward, the positive three-cell reconstruction can
round below the normal boundary before the final scaling. The old path
formed a pre-rounded integer image instead and spuriously returned the
smallest normal. Reusing the positive native radix reconstruction and
sign, with zero bias for effective 64-bit precision, preserves the
pinned result and actual underflow.

Just below the boundary, effective precision is 63 bits, its divider
is 2 and its signed bias is 2^64. Here the pinned sequence uses the
remainder of the **hardware-rounded, signed radix reconstruction**,
rather than the low bit of the mathematical coefficient. The private
helper executes native x87 FPREM and subtraction to populate bulk and
fraction. The existing stage applies the signed tail, bias, carry and
native scalbnl effects. It does not force the precision or rounding
mode, fabricate flags from observed bits, or call a host libc.

The actual gate proves bounds and the two effective precisions. The
layout/image proof checks both bias images, exact signed residual
pieces, scale and the choice of one-bit versus zero-bit chop. A weakened
exponent bound and an executable bias-offset mutation are both rejected.
The pre-existing live radix proof gives exact cell decomposition;
the raw frontend lifetime, workspace numerical refinement, x87
instructions and ABI remain explicit trust boundaries.

Run `tests/strtod/near-min-dec80.sh NATIVE_CORE [PRIOR_CORE]` with the pinned
references. The retired stage's admission and bias mutations no longer run.
The live comparison checks bits, errno, both hardware status banks, public
fenv, end/count and retained control on pinned/static, native/static and
one PIE through both loaders. Every row must match musl; an optional prior
stream must differ somewhere or it is not a valid control. Both sides
of the threshold also run through all four frontend types with input
terminators against separate read-only guard pages and a 16 KiB stack
between inaccessible pages. The known cases have identical subnormal
bits but legitimately different errno/underflow behavior across sides.
