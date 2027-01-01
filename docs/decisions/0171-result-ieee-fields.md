# 0171: Prove the C categories and copied sign

**2027-01-01 · Adopted**

The pinned `math.h` maps NaN, infinity, zero, subnormal and normal to
0 through 4. Prove the public `__fpclassify[f]` results from those
IEEE categories, including both zero signs and every NaN encoding.
`copysign[f]` preserves every non-sign bit of the first operand and
uses the second operand's sign. The shared proof relates the integer
field implementation to vstd's IEEE magnitude and sign model under
existing bit transport H1. Nothing here models arithmetic or flags.

The wrong classifiers clear an exponent bit before the live call;
the sign-copy controls exchange the live operands. Both must lose
the public result. Check the existing native math fixtures and object
pairs on the combined result-D tip. The first x86 run (53176504006)
proved the crate but found erased-proof panic stubs in the object.
Mark the two exported proof helpers inline so neither compiler emits
an executable copy.
