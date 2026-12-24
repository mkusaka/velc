# Binary80 complex inverse sine compatibility
The configured musl v1.2.6 x86-64 order forms 1-(x-y)*(x+y)
and -2*x*y in x87, then feeds the owned csqrtl and performs the
complex addition and owned clogl before returning the rotated x87
components. casinhl additionally rotates before/after casinl.
The csqrtl implementation deliberately narrows its input to binary64
as in the pin. The addition and clogl still run at binary80 width;
this is not forwarding to casin/casinh. For a real 2^600 input the
mathematical imaginary magnitude acosh(2^600) is finite, whereas
the pinned formula yields a nonfinite component. No general full-width
accuracy, correct rounding, or mechanical proof of x87 is claimed.
Static and identical PIE four-way raw covers 480,000 cases per route
and all RC modes, three x87 precisions, sticky flags, noncanonical
encodings, signs and errno. Traps are masked. No named upstream driver.

Generate only this owner source using `generate-casin80.py MUSL_SRC
MUSL_BUILD`. The native negative alters exactly the final casinhl
rotation and requires the known positive half-input phase witness
to reject it. This is not a verifier proof.
