# 0294: Keep the binary80 scanner's bounded text fallback

**2027-01-02 · Trial not adopted**

X86-64 `fscanf` retains a 1,355-byte bounded binary80 text parser even
though its lexer has already consumed the item and rewritten its
significand as digits with an optional scale. Keep hexadecimal, small
integers, the compact decimal fast path, the normalized limb conversion
and the x87 stage unchanged. Read only the rewritten token in the cold
fallback. This is separate from the refused narrow-scale bridge: no
lexer, hidden ABI, argument, raw premise or exact-IEEE policy changes.

Initial attribution/verify/scan80 jobs 53295602345/53295610098/53295617954
failed; fix helper module paths and formatting. Attribution 53296196483
then showed the text parser left the scanner links. The replacement was
472 B and saved 856 B per `fscanf`/`sscanf` layout. The compact path and
normalizer stayed. The paired run 53296665077 passed behavior but failed
4/40 timing rows: default short `sscanf` in both thread counts (up to
+5.09%/+1.863 ns), and alternate narrow `sscanf` in both counts (up to
+8.40%/+12.942 ns). Extended fallback rows met the joint gate.

Add a checked reader for the exact significant span and signed suffix.
Verify 53298092412 and the wrong-sign proof 53298099173 passed.
Pair 53298106341 saved 784 B per scanner/layout and restored the short
rows, but failed both alternate narrow rows (+8.84%/+10.346 ns and
+9.14%/+10.730 ns). Repeat 53299236141 reproduced both losses (up to
+8.43%/+9.979 ns). The narrow symbols kept their sizes; alternate
`numeric` moved from offset 0 to 32 modulo 64 and `vsscanf` from 48 to
32. These addresses do not establish why timing changed.

With the suffix reader out of line, 53300170890 saved 672 B per
`fscanf`/`sscanf` layout (text −720 B, read-only/unwind +48 B) and
restored the narrow rows. Default two-thread short `sscanf` still
failed both limits (+5.32%/+1.550 ns, A/A ratio Q3 1.0080). All three
revisions saved 192 B in each `strtold` layout; `strtod`, `wcstod`,
initialized writable data, BSS and pinned musl size buckets did not
change. Latest x86-64 assembly 53300177062 passed.

All paired x86-64 behavior gates passed: 1,152 short-window records,
static/owned PIE parity, distinct IEEE override, 16 KiB guarded stacks,
and 1,200 shipped corpus inputs with existing exclusions. The earlier
text suite 53297008201 passed. On Arm, pair 53298320740 confirmed
byte-identical scan/strtod objects and archive, unchanged sections for
all five surveyed roots, 600,000 scan cases and 1,200 corpus inputs.
All 40 joint timing rows passed, four individual-limit misses within
A/A. Arm verify 53296215881 and assembly 53298306795 passed on the
preceding x86-only revisions.

All 3,314 source-map verdict classes and assumptions are unchanged;
33 explanations differ. No new trust or C ABI change. Keep the original
fallback: the measured size savings did not preserve native speed in
both layouts. No trial code or harness changes ship.
