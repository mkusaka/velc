# Binary80 complex inverse cosine compatibility
Pinned musl v1.2.6 x86-64 computes cacosl with the owned casinl followed
by x87 subtraction from pi/2 and imaginary sign inversion. The owned
casinl retains the pinned narrower csqrtl step. cacoshl captures the
original imaginary sign before its call to cacosl and selects the
return rotation from that sign, including a negative imaginary zero.
At -2±i0 the imaginary components have opposite signs, and at real
2^600 cacosl has a nonfinite imaginary component where the ideal
magnitude acosh(2^600) is finite. No x87 precision or ABI proof, no
host forwarding, and no named stock test for these two symbols.
Four-route native comparison covers both x87 result lanes, all RC,
three PC settings, signed zeros, status, MXCSR and errno.

A separately compiled native negative inverts the actual sign branch.
The same C limits object then rejects the incorrect cut. This is a
positive/negative machine behavior check, not a verifier proof.
