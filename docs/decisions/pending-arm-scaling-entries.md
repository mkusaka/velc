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

The first Arm verifier run (53130519264) stopped at invalid quantifier
syntax; a named schedule predicate supplies the trigger. Rustc matched
x86-64 (53130536051) and the Arm `velc_bytes` object, but the initial Arm
`velc_c` object differed (53130525007). The wrappers now stay beside the
old definitions. The x86-64 work verifier stopped at the math-source hash
(53130529615). The two certificate consumers still see the same modeled
source expressions, and only that file's certificate hash is renewed.
The second Arm trial proved the entries (53131189053), but the equivalent
`while` changed the emitted `scalblnf` schedule in the C crate (53131195078).
The checked loop now uses the original Rust range traversal. Arm rustc
initially rejected its proof-only index as unused (53132228692, 53132235674);
the index's name now marks its proof-only use.
