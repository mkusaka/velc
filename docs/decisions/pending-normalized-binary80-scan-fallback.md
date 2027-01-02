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
crate's lint rules before rerunning.
