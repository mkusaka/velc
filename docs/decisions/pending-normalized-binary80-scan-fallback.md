# Try reading normalized binary80 scanner tokens in the cold fallback

**2027-01-02 · Trial in progress**

X86-64 `fscanf` retains the 1,355-byte bounded binary80 text parser even
though the scanner has already consumed the item and rewritten its
significand as digits with an optional signed scale. Keep hexadecimal,
small integers, and the existing compact decimal fast path. Read the
normalized token only after those paths decline. Feed the same bounded
span and scale to the existing binary80 normalization and x87 stage.
Keep the public text parser, exact-IEEE policy and AArch64 paths.

This is distinct from passing a checked scale to the narrow path: no
lexing, hidden ABI, argument or cross-crate premise changes. Validate
the cold token before conversion, using the existing checked digit and
exponent readers. Check digit spans, end, flags, errno, guard stacks,
and timings for narrow and extended conversions in both layouts. Add
reduced-PC decimal scale, saturated exponent and special-value witnesses
for string, FILE and wide scanning. The trial does not claim a proof of
full scanf composition or a measured size saving yet.

The initial x86-64 attribution (53295602345), verification (53295610098)
and scan80 suite (53295617954) failed. Fix the helper paths to use the
x86-64 `float_parse` module and format the new function according to the
crate's lint rules before rerunning. X86-64 attribution 53296196483
saves 856 B in both `fscanf` and `sscanf` layouts (text −864 B, read-only
and its unwind subset +8 B). The 1,355 B bounded text parser leaves the
scanner links; the new fallback is 472 B, and the 988 B normalizer and
1,171 B compact path stay. `strtod` and `wcstod` are unchanged in the
section buckets; `strtold` loses 192 text bytes. Pinned musl sizes did
not change. Revised x86-64 verify 53296203984 passed. All 3,314 source-map
verdict classes and assumptions match; 33 explanatory rows differ.

The initial x86-64 pair 53296665077 passed the 1,152 window records,
owned PIE, exact-IEEE and 16 KiB stack tests, and 1,200 shipped corpus
inputs with existing exclusions. Four timing rows missed both limits:
short `sscanf` default in both thread counts (up to +5.09%/+1.863 ns)
and narrow `sscanf` alternate in both counts (up to +8.40%/+12.942 ns).
The extended fallback rows met the joint gate. Give the scanner its
own checked suffix reader instead of calling the generic exponent
helper. State the exact digit bounds and signed scale, and reverse the
sign in the wrong version. Revised verify 53298092412 and the wrong
sign control 53298099173 passed. Pair 53298106341 preserved the same
behavior, saved 784 B per scanner/layout (text −800, read-only and
unwind +16) and left 192 B of text savings in `strtold`. The short rows
recovered, but both alternate narrow `sscanf` rows still failed
(+8.84%/+10.346 ns and +9.14%/+10.730 ns). Repeat with the relevant
linked text addresses visible; do not adjust either timing layout.
The repeat 53299236141 again failed both alternate narrow rows,
+7.98%/+9.505 ns and +8.43%/+9.979 ns. The narrow symbols kept their
sizes; alternate `numeric` moved from offset 0 to 32 modulo 64, and
`vsscanf` from 48 to 32. These offsets do not establish a cause. Outline
the new suffix reader independently of the cold result builder and
recheck without changing the narrow path or either link command.
