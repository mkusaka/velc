# Four deeper binary80 decimal subnormal strata under masked x87 PC24/53

This extends the default pinned-musl pathway only from normalized
exponent −16387 through −16384 (adjusted decimal position −4932 or
−4931). It requires masked x87 PC24/53, a positive normalized
coefficient, nonzero residual class, 1–320 retained significant digits
with no capped sticky bit, and at most 4096 consumed input units. The
adjacent near-minimum pathway remains unchanged. Deeper values,
nondecimal forms, unmasked modes, PC64, and the exact-IEEE policy retain
their prior behavior.

If the binary exponent is e, native scale is e−63 and the pinned
effective precision is 64 + scale + 16445. Only the 59–62 bit range is
admitted: chop 2–5, divisor 4/8/16/32 and exact signed bias 2^(63+chop).
As in the adjacent boundary fix, this stage computes the remainder and
subtraction on the already hardware-rounded signed three-cell seed;
it does not split the pre-rounded integer coefficient. The new
ten-byte private thunk loads the checked exact integer divisor and
enters the same real x87 FPREM/subtraction body as the one-bit route.
The existing stage handles signed tail, bias, carry, errno and native
scalbnl. The route neither forces a control word nor infers floating
exceptions from output bits.

The live gate, effective precision, divisor equals 2^chop, signed bias
and residual images, and stage-scale bounds are machine checked.
Admitting one more exponent and changing one power-of-two divisor are
rejected executable mutations. Raw C lifetimes, the existing workspace
numerical refinement/rounding relation, SysV operand transport and actual
hardware instructions remain explicit trust boundaries.

Run `tests/strtod/deeper-min-dec80.sh NATIVE_CORE [PRIOR_CORE]` with the pinned
references. The old admission and divisor mutations were retired when the
shared ring replaced these stages. Static binaries and one PIE under both loaders use the
same fixture object. Results compare full 80-bit images, end/count,
errno, public fenv, both hardware flag banks and unchanged controls,
across both built-in locales, four frontends, the three valid PC modes
and all rounding directions. Excluded cases are checked byte-for-byte
against the prior core if supplied (they are not passed off as pinned
parity). Separate read-only narrow/wide input guards and a protected
16 KiB stack cover both ends of the admitted exponent window. Compressed
streams are kept only for the life of the paired gate.
