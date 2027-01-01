# 0164: State the full printable-number result of a64l

**2027-01-01 · Adopted**

musl 1.2.6 `src/misc/a64l.c` reads at most six digits in the alphabet
`./0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz`, stopping
at the first byte outside it. Digits are least significant first. The
sixth digit supplies two bits to the low 32 bits, which sign-extend to
`long` on both LP64 targets. No byte after the stop is needed or read.

Relate each lane of the returned word directly to its alphabet rank in
the input loan. The signed result is canonical for that 32-bit word.
This replaces the existential encoded array in the entry contract. Keep
the native scan, join and sign extension, with no new caller condition
or trusted code.

The real join control zeroes the sixth operand and must fail the lane
assertion; the return control zero-extends and must fail the C
postcondition. Trial 53173508087 showed both refusals, but the join
control was incorrectly registered as postcondition-only. The fixture
checks signed and sixth-digit cases against musl; its standalone kernel
control still rejects a misplaced sixth digit. Run the combined result-C
gates on both targets.
