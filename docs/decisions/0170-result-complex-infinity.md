# 0170: Prove the C complex infinity projection

**2027-01-01 · Adopted**

C `cproj[f]` leaves both component encodings unchanged unless either
component is an infinity. The projected point is positive real infinity
and imaginary zero of the input imaginary sign, including when that
component was a NaN. Relate the live bit operation to these IEEE values
with the shared H1 field proof. The existing Arm Kani check does not
supply the x86-64 result; this proof runs on both. Binary80 is out of scope.

Swap the two actual projection inputs for each width; the executable
result contract must fail. Check `tests/math-complex` and native object
equality at the combined result-D tip without modifying the arithmetic.
