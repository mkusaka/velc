# Native binary64 general integer-order Bessel
The pinned Linux x86-64 musl v1.2.6 SunSoft algorithm calls only owned
j0, j1, y0, y1, fabs, sin, cos, log and sqrt. No forwarding or float
general-order API. The real order helper produces |n|-1, safely
representing INT_MIN, and the real asymptotic selector is modulo 4.
Mutations to both are rejected before object emission. Floating
recurrences, termination under numerical inputs, sign of the final
floating-point scalar, flags and ABI are native-tested/reviewed, not
mechanically proved.

Algorithm audit: jn handles 0 and ±1 by dispatch, signed zeros and
infinities before recurrence, and divides between forward recurrence
(nm1 < |x|), tiny Taylor/explicit zero (|x| < 2^-29, nm1 > 32 returns
zero), and continued-fraction/backward recurrence. The continued
fraction tests Q >= 1e9, and the backward path selects scaled recurrence
via the original log estimate and rescaling criterion at 2^500.
Both functions have a large argument phase path at 2^302. yn rejects
negative nonzero x and takes the zero pole from y0/y1; forward recursion
also stops on the original high-word test for negative infinity.
Other inputs can require work proportional to |n|; there is no newly
introduced order limit or promise that enormous orders are fast.

Same C object static and unchanged PIE across both providers:
480,000 complete integer order/result/FP status/errno records per arm.
The fixture bounds ordinary orders to magnitude 256, except INT_MIN
and INT_MAX on the obvious early paths (signed zero, nonfinite or
|x| >= 2^302). It uses timeouts as fixture safeguards, not API
semantics. Results include near poles, subnormals, seeded sticky
flags, varied SSE/x87 control state and all rounding directions,
with floating traps masked. Unmodified yn.c is silent; unmodified
jn.c returns rc0 but always reports the same pinned numerical
diagnostic at n=5, x=0x1.1f9ef934745cbp-1.

Independent mpmath 1.3.0 at 170 decimals sampled 641 points with
|n|<=32 and 2^-16<=|x|<=65536 within the function's finite real
domain. Max |error|/max(1,|ideal|) is 5.25e-16 for jn and 1.34e-15
for yn. Very large magnitudes near the pole produce large absolute
error, while some outputs near zero show very large ULP distance.
This is neither a global error bound nor a correctly rounded claim.
Regenerate: python3 crates/velc-besseln/regenerate.py MUSL_SRC CONFIGURED_BUILD
