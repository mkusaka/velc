# Check the bounded scalar scaling schedule on Arm

**2027-01-01 · Trial**

The AArch64 `scalbn` and `scalbnf` entries forward both by-value
operands to verified scaling loops. The loops relate the finite sequence of
native products to the existing checked, clamped exponent plan. H3 names
the two register-only Arm multiplications with their factor encodings; no
numerical rounding, exception flags or trap behavior is proved. The x86-64
implementation remains outside this proof.

The C and inner entries each have a wrong exponent or factor control.
The comparison baseline is `61089ff16b9764250eea4076cffe87aa2a27e7c2b64165086bd10d150e3e469a`.
`tests/math-edges` calls both functions; the Arm math probe also names both.
