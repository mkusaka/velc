# 0169: Prove complex component results at the C entries

**2027-01-01 · Adopted**

C and musl `creal[f]` and `cimag[f]` return the indicated real or
imaginary component. The C-entry postconditions now state exact scalar
encoding, which distinguishes the signs of zero and NaN payloads.
The existing executing field projections prove it without a new premise
or a floating-point comparison. The prior Arm bounded result remains
valid; the missing full result rows are on x86-64.

Check both native complex ABIs with the existing complex fixture. A
wrong version returns the other live field for each width and component
and must fail its projection contract. Verify the combined result-D tip.
