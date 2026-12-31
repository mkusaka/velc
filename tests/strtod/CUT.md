# Finite mantissa bit cuts on x86-64

At a supplied index, `cut_words` proves the indexed bit and whether any
lower bit is set. Out-of-range words denote zero. The binary80 hexadecimal
reader uses only the sticky bit. Given the coefficient bit length,
`hex_window` checks the index and aligns the two words that contain the
first 17 digits. The low end is a multiple of four bits, so its offset
is at most 60 and the prefix takes at most 68 bits. Short inputs are
padded on the right. The caller's bit length and the whole x87 policy
are not proved by this helper. The binary32/64 hexadecimal power-of-two test
uses `low_bit`, not `cut_words`.

The bounded binary80 reader builds the first 16 significant hex digits
in one word. `hex_word` proves the exact append for a prefix below 2^60
and a digit below 16. The parser, outside this proof, counts significant
digits rather than bytes. Starting with digit 17 it uses the limb loop;
the 300-digit limit and the discarded tail are unchanged. For the bounded
coefficient, the cursor after the radix point gives the fractional count
when the digits end. Advancing the end by one has the same checked
wrapping effect as the per-digit counter; counting the point fails the
contract.

Dropping lower-word sticky contribution was accepted by the former
unchecked implementation and is rejected by the actual new postcondition.
Pairing targets the finite hex rounding neighborhood on both sides of the
word boundaries, three halfway formats, signs, and all four rounding modes.

For binary32/64 decimals with at most two coefficient words, the reader
calls `scale_window` directly with a zero high word. For longer inputs,
`scale_coefficient` calls it on the highest three words, adds 64 to the
shift per omitted word and includes those words in the sticky bit using
`cut_words` at a word boundary. The proof takes the active length and
backing words as given. The scaled reader can decline an uncertain
rounding or range boundary; the full ratio remains intact.

One mutant omits the whole-word shift and another omits only the
skipped words' sticky contribution. Separately, the live decimal test
parses 2^192 + 1 at scale zero: only upward rounding advances the double
above 2^192. The low word is the only source of inexactness.
