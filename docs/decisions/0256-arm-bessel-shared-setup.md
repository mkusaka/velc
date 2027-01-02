# 0256: Hold the Arm Bessel setup trials

**2027-01-02 · Trial not adopted**

The correction polynomials for j0/j1/y0/y1 use the same band and squared
argument for both rational terms; jn and yn also use these functions as
seeds. Trial 53252482737 shared that setup and retained the duplicate
floating operation when inexact traps were enabled. The step 126 rows
improved 3–6 ns for order one and 7–10 ns for order twelve, but still
trailed musl in both layouts.

Trial 53254128352 also converted the exactly doubled integer recurrence
coefficient instead of multiplying its binary64 image. The native Arm
bit/flag suite matched all 309,936 calls across the six functions. The
extra step brought the survey rows to 204/204 ns for jn and 208/208 ns
for yn, against musl 191/192 and 193/192. Settled gains remain under 15
ns. Several x86 rows moved despite the changed files being Arm-only
and linked x86 section sizes staying identical. Do not land this trial
as a closure. Retain the existing sin, cos, sqrt, and Bessel calls and
their interposition; sharing a public call is not an equivalent change.
