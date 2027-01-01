# Finite mantissa bit cuts on x86-64

The default hexadecimal reader verifies bounded progress, head and tail
capacity, exact per-digit append, nibble slot positioning and the exponent
transition and scale arithmetic. It supplies eight head and at most nine
fractional hexadecimal digits plus sticky to the x87 stage for all three
widths. The rational quotient theorem no longer applies to default hex.
The physical floating operation sequence and its effects use the
`FP80-HEX-X87` premise; the native tests compare musl results and effects.

The separate exact-IEEE reader still uses `hex_word` for the first 16
significant hex digits of its bounded binary80 path. This proves the
append for a prefix below 2^60 and a digit below 16. The limb loop and the
300-digit limit belong to that route, not to the default reader.

At a supplied index, `cut_words` proves the indexed bit and whether any
lower bit is set. Out-of-range words denote zero. Its live default client
is the decimal coefficient window below.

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
