# Verified live mantissa quotient iteration

Each actual Big::div_small_quot iteration operates on the nonnegative
active remainder A and current aligned divisor B. It takes the
subtraction exactly when A >= B (including equality); the resulting
value is A - B then, or the unchanged A otherwise. The subtraction
cannot borrow out of the active width. When 0 < B and A < 2B, the
new residual is in [0,B). The bit mask is updated exactly when the
subtraction is taken, keeping the previous index-modulo-64 behavior.

The same iteration then halves B exactly, propagating the bit from the
higher source word into the next word's high bit and preserving
the Euclidean quotient/remainder identity through trimming. The new
divisor is canonical, with a zero backing suffix; this is the
representation condition the next checked iteration uses.

This does not establish the caller's initial alignment, that the initial
left shift never clips high words, that the bit count fits 64, or the
whole-loop quotient/final rounding theorem. The iteration properties
apply to the actual bounded word arrays without an assumed machine or
foreign floating-point result.

Two old live mutations (ignore incoming halving carry, and skip
subtraction when equal) still verified but changed 1768 and 480 of
5600 ordinary decimal native records respectively. The new proof
rejects both. Prior, candidate and pinned decimal records agree;
the unmodified 17280-row hex gate and guarded 16 KiB binary80 stack
cases also pass in reference/candidate static and same PIE.
