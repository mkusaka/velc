# Check the signed operand of difftime

**2027-01-01 · Trial**

`difftime` checks that the native signed conversion receives the existing
64-bit wrapping difference, which is the ordinary subtraction whenever
that subtraction is representable. H4 names the register-only conversion
on each CPU; the contract does not assign a rounding mode or prove a flag
or trap effect. No runtime change or new C precondition is intended.

Swapping the two times must fail the entry's postcondition.
`tests/cpuclock/smoke.c` and `tests/aarch64/gaps/clocks.c` call `difftime`.
The object baseline is `61089ff16b9764250eea4076cffe87aa2a27e7c2b64165086bd10d150e3e469a`.
