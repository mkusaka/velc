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
the scanned whitespace/sign position on the narrow rational fallback.
Accept a large hex improvement without requiring musl speed in every
row, but do not accept a regression beyond the identical-binary control.

**Benefit.** The inline reader trial saved at least 1,100 B per scanner,
matched 8.64 million raw observations (53191132164), and ran short
`strtold` at 1.162/1.169 times musl (53190240248). The 64-round decimal
repeat found the wide short regression (1.016/1.006 times base;
53191812190). Moving the hex check behind the decimal certificate
returned it to 0.985/1.005 against A/A 0.996/0.995 (53192260972).
The paired grid and rare-input run (53193530123) saved 1,036/1,020 B
in `fscanf` and 1,020 B in `sscanf` across layouts. Short `strtold` used
0.439/0.428 times the base's time. No frequent or rare hex timing row
was slower than base beyond its A/A control.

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
