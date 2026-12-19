# Finite hexadecimal mantissa bit cut

The shared wide/narrow backend chooses the exact retained bit at the cut
offset. A sticky bit is true exactly when an earlier bit in its word or a
nonzero earlier stored word exists. Out-of-range words denote zero and
the bounded loop never visits missing storage. This proof connects the
live binary32/64 compatibility route and native binary80 converter to
the actual bit window; it does not prove the remaining mantissa/ratio
construction or the whole pinned x87 policy.

Dropping lower-word sticky contribution was accepted by the former
unchecked implementation and is rejected by the actual new postcondition.
Pairing targets the finite hex rounding neighborhood on both sides of the
word boundaries, three halfway formats, signs, and all four rounding modes.
