# Extended inverse angles on Linux x86-64

Pinned musl 1.2.6 selects the x86-64 assembly overrides (see crate MIT notice),
not the generic C rational polynomials. We reproduce the selected operations
using only x87 with binary80 stack input and ST0 result: form
sqrt((1+x)*(1-x)), then apply FPATAN with argument ordering appropriate to the
angle. Native acos clears the root sign because directed rounding can produce
negative zero at +1. No calls, downcasts, new runtime or special NaN canonicalizer.
Input encodings, x87 CW, arithmetic precision, FPATAN precision, hardware
rounding/status and ABI are tested only; no machine proof of these instructions.
The preexisting x87 owner proof has not been extended or attributed to these APIs.

The same application object records binary80 return bits, entire x87 status
and control word, MXCSR and errno over 480,000 rows across four x87 rounding
modes, three valid precision controls, varied sticky bits, noncanonical
encodings, signed zeros, signed near-one values and finite out-of-domain values.
Compare all rows with static and identical PIE execution across both runtimes.
Stock unmodified libc-test asinl and acosl both ran silently in all four
configurations. The endpoint negative deliberately deletes FABS in actual
source and must reject the downward signed-zero result.

The independent mpmath 1.3.0 diagnostic uses 180 decimal digits and exact
dyadic directed encoding on 39,340 in-domain outputs per operation under
full x87 precision: asinl 20,393 exact / maximum 3 encodings away; acosl
32,127 exact / maximum 2. This is held-out numerical characterization,
not a uniform ULP bound, correctly rounded guarantee, or evaluation of
unmasked traps or reduced precision error.
