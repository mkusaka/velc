# Finite mantissa bit cuts on x86-64

The default hexadecimal reader verifies bounded progress, head and tail
capacity, exact per-digit append, nibble slot positioning and the exponent
transition and scale arithmetic. It supplies eight head and at most nine
fractional hexadecimal digits plus sticky to the x87 stage for all three
widths. The rational quotient theorem no longer applies to default hex.
The physical floating operation sequence and its effects use the
H10 (`FP80-HEX-X87`) premise; the native tests compare musl results and effects.
The old multiword hexadecimal window and its x87 bias helpers are not part
of this route.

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

The decimal mutants reject omitting the whole-word shift or dropping the
skipped words' sticky contribution. `cut-matrix.c` also parses decimal
2^192 + 1: only upward rounding advances the double above 2^192, and the
low word is the only source of inexactness. Its 17,280 hex records check
native parity, not the retired integer cut. `negative.sh` now corrupts an
executing hex fractional digit; the mutated source must emit no object.
