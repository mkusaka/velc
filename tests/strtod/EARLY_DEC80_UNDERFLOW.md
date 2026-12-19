# Pinned early binary80 decimal underflow

For the default pinned-musl profile, a nonzero decimal token with
adjusted position less than −16573 admits the pinned early underflow
operation only for masked x87 PC24/53, 1–320 retained digits, no
clipped-digit sticky bit, and at most 4096 consumed units.
Hex, zero, the boundary and above, overflow, PC64, unmasked and the
explicit IEEE profile retain their previous behavior.

The checked operand is the positive minimum normal binary80 image
(J significand, exponent field 1). The existing early-overflow helper
performs the same two x87 multiplies with this different explicit
operand. ERANGE is set ahead of arithmetic. No control-word write,
manual saturation bits or software exception synthesis. For directed
rounding away from zero the real PC24/PC53 result can be respectively
2^40/2^11 subnormal quanta, not the single quantum emitted by the old
fallback. Public fenv can match while the x87/SSE sticky banks differ.

The proof captures the live threshold, bounded admission, integer sign
and exact operand image. Scope and operand exponent mutants are
rejected without an emitted object. Workspace lexical normalization,
C lifetimes and hardware remain explicit boundaries. Replay with
early-dec80-underflow.sh NATIVE_CORE [PRIOR_CORE [MUSL_LIB]], then the
existing early-dec80-overflow.sh to check the shared helper remains
correct. The same object is linked to both static libraries and one
PIE run under both loaders; compressed raw streams are temporary.
