# Finite hexadecimal mantissa bit cut

At a supplied index, `cut_words` proves the indexed bit and whether any
lower bit is set. Out-of-range words denote zero. The binary80 hexadecimal
reader uses only the sticky bit. It chooses the index and assembles the
retained prefix in ordinary Rust; the proof does not cover those steps or
the whole x87 policy. The binary32/64 power-of-two test uses `low_bit`,
not `cut_words`.

Dropping lower-word sticky contribution was accepted by the former
unchecked implementation and is rejected by the actual new postcondition.
Pairing targets the finite hex rounding neighborhood on both sides of the
word boundaries, three halfway formats, signs, and all four rounding modes.
