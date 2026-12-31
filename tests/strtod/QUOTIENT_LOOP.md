# Whole finite mantissa quotient loop (conditional)

The general Big::div_small_quot path executes one checked loop. The
16-word compact path can instead divide a two-word numerator by a
32-bit divisor in two digits (see [the compact plan](COMPACT_PLAN.md)).
Let A be the initial numerator, B the actual aligned divisor presented
to the loop, and k its starting bit index. If k < 64, B > 0, B is an
exact multiple of 2^k, and A < 2B, write D = B / 2^k. On return the
machine-checked result is q = A / D and r = A % D, in the current
numerator limbs. Its Euclidean identity A = qD + r and 0 <= r < D are
proved for the actual arrays, not a model-only shadow loop.

The loop invariant keeps the current B exactly D times its binary
place, the remaining numerator below twice B, and the emitted q
without bits in unvisited positions. Each iteration's proved compare,
subtract and halve operations therefore preserve the numeric relation.
The bit-vector lemma proves that OR of the chosen bit contributes its
integer place exactly. At the last bit, the residual is less than D.
For wider indices the same runtime loop preserves the pre-existing
modulo-64 mask behavior; no Euclidean 64-bit quotient is asserted there.

This does not yet prove that every converter caller establishes exact
initial alignment, that its left shift does not clip high words, or
that its bit count is below 64. Nor does it prove complete converter
or rounding policy correctness.

Skipping the least significant step passed the old proof (113/0) but
changed 384 of 5600 ordinary decimal records; the new loop proof rejects
the same mutation. Prior and candidate decimal output bytes match.
Pinned decimal and hexadecimal gates (5600+17280) and 16 KiB guarded
binary80 stack tests pass in both static executables and the same PIE.
