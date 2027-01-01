# 0170: Prove the C complex infinity projection

**2027-01-01 · Adopted**

C gives the value of `cproj[f]`: the argument, unless either component is
an infinity; then positive real infinity and an imaginary zero with the
sign of the input imaginary part, also when the other component is a NaN.
C does not promise the encoding of a NaN that passes through. Musl 1.2.6
returns its argument there, and Velc's contract follows it: on these two
ABIs both component encodings stay unchanged. Relate the live bit operation to these IEEE values
with the shared H1 field proof. The existing Arm Kani check does not
supply the x86-64 result; this proof runs on both. Binary80 is out of scope.

Swap the two actual projection inputs for each width; the executable
result contract must fail. Check `tests/math-complex` and native object
equality at the combined result-D tip without modifying the arithmetic.
