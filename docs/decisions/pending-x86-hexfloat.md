# Share musl's hexadecimal sequence on x86-64

**Candidate, pending final checks**

**Tried.** A 17-nibble binary80 prefix saved 280 B per scanner but left
short `strtold` at 1.878/1.820 times musl (53185472690). An exact small
normal shortcut still took 1.452/1.407 (53185804424). Adding a separate
dyadic binary32/64 cut added 544 B per scanner and left long `strtod`
at 2.879/2.857 (53185923575). Skipping a sticky suffix beat musl on long
`strtold` but slowed alternate wide long decimal to 1.104 times base
(A/A 0.990; 53186287072). An exact PC64 shortcut still missed short and
boundary (53186637203). After the scanner repair, an immediate prefix
probe still lost alternate long narrow decimal and raised wide links by
1,360/1,376 B (53202323484), above the 1,300 B cap. Specializing the
decimal digit decode still slowed several long decimal cohorts (53205819386).

**Decision.** Replace default x86-64 hex with one bounded reader and the
musl 1.2.6 x87 sequence for binary32, binary64 and binary80. Keep the
separate exact-IEEE build and the AArch64 rounding and errno policy.
Keep the wide compact decimal front before the hexadecimal probe. Reuse
the whitespace/sign position on the rational fallback, skip irrelevant
keyword probes, and end its digit loop at the source length. Accept a large
hex improvement without requiring musl speed in every row, but no regression
beyond the identical-binary control.

**Benefit.** Before the decimal guards, probing hex first slowed short
wide decimal (53191812190). The current paired grid saved 596 B per
scanner in both layouts. All 504 hex timings per layout improved; the
median frequent ratio to base was 0.218. Short `strtold` was 0.434/0.433
of base and 1.187/1.167 of musl. Narrow-only links grew 1,144/1,160 B and
wide-only links 704/712 B (53206549983). The 64-round decimal repeat was
within A/A; `wcstod` long measured 0.954/0.967 (53206549135), after a
1.005 median versus 1.002 A/A upper quartile in the full grid. Native
search matched 8.64 million result/end/errno/flag observations (53206726652).

**Accepted costs.** Up to 1,300 B extra in static links using only
`strtof`, `strtod`, `wcstof`, or `wcstod`; short narrow `strtold` still
trails musl. Default hex no longer uses the exact-quotient proof. The
lexical and operand checks remain live. The retired quotient and masked
range-guard checks are not claims about the replacement; reject a wrong
fraction digit in Verus and a wrong x87 operation in the native suite.
[H10 (FP80-HEX-X87)][assumptions] names the native result/effect premise,
separate from M111 and the unchanged decimal quotient proof. The existing
`align` proof needed a larger local solver budget after adding the hex
checks; its body and obligations are unchanged.

**Arm control.** Velc is correct on binary128 M27 nearest rounding and
M105 default-overflow `errno`; IEEE 754 itself does not specify `errno`.
A scratch musl-policy variant matched the disputed rows for +128 B per
link, with most times within 1% and the boundary faster (53189796325).
It is not shipped or evidence of universal parity.

**Revisit if** a measured refinement closes the remaining hex gap without
raising decimal or rare-input cost, adding another route, or claiming
native effects from integer proofs.

[assumptions]: ../assumptions.md
