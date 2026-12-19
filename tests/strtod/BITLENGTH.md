# Verified native bit length and representable quotient

The live word-width path uses Rust's existing CLZ primitive and the
pinned vstd specification and proved leading-bit lemma. The returned
width is zero for zero; otherwise it identifies the sharp interval
[2^(width-1), 2^width). That interval is lifted to the actual
canonical little-endian Big limbs, including a nonzero highest word.
No new assumed raw-memory facts or hardware wrappers are introduced.

The native quotient setup uses those exact widths. If the width
difference is negative, the numerator is smaller than the positive
divisor. Otherwise the aligned divisor fits the actual array and is
strictly greater than half the numerator. This discharges the
previously independent alignment and loop starting premises.

The composed live entry proves the exact Euclidean quotient and
remainder for canonical operands, a positive divisor D, and
A < D*2^64, the exact criterion for a representable u64 quotient.
If the initial index is 64, the extra trial is provably rejected,
so only the 64 representable positions contribute. There is no
runtime special-case branch for this theorem. No correctness result
is asserted for an unrepresentable quotient. This does not yet show
that all higher converter paths meet the input conditions, prove
their source rational construction, or prove full rounding semantics.

A real one-position-too-low mutant verified on the old source (138/0)
but changed 864 of 5600 ordinary decimal native records. The new
proof rejects that mutant and the independently shortened CLZ width.
Previous and candidate decimal bytes match. The native gate includes
184 binary80 decimal cases; scratch-only instrumentation observed
96 actual k=64 trials without changing artifact results. No
instrumentation is in the release. Pinned decimal/hex, the width gate,
and guarded 16 KiB binary80 stacks pass in reference/candidate static
and same PIE.
