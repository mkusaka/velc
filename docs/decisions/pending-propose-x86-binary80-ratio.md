# Try an exact ratio proposal for the short binary80 cut

**2027-01-02 · Trial in progress**

The x86-64 `fscanf` link retains a separate 65-bit specialization of
`scaled::parts` inside `normal_cut80`. For the existing −27 through +27
short-scale window, estimate the binade from numerator and denominator
bit lengths, correct it by a comparison, and propose the 64-bit integer
quotient. Keep the checked exact certificate and its three mutations,
falling back as before if the proposal cannot be certified. This does
not share or replace the narrow scanner engine, the cold binary80
parser, the radix scaler, or the x87 rounding stage.

A host model matched an independent decimal quotient and half-cell
calculation in 259,160 cases, with shifts through 126 bits. Omitting
the binade correction produced a subnormal proposed significand for
8192e-27; certification must reject an unnormalized proposal. This
model is not evidence about executing code, linked bytes, performance,
or the x87 environment. Check for newly retained division helpers
before investing in paired native qualification. No new trust intended.
