Native tgamma/tgammaf reproduce the pinned musl Lanczos, reflection,
factorial and exceptional paths. The float entry uses a hardware
binary32-to-binary64 conversion, the shared native double body, and
hardware narrowing as the fixed reference does. The only native
dependencies are owned floor/exp/pow and hidden scalar trig kernels.
The C source license and exact source hashes are under velc-gamma.

The real executable word classifier checks sign, special exponent,
reciprocal threshold and far tail. The factorial index and reflection
integer reduction are checked, not the floating polynomial, rounding
and hardware effects. The same-object four-way benchmark-independent
gate checks result bits, both FP state banks and errno. A separate
high-precision ideal diagnostic samples moderate finite inputs and
reports encoding distance, not a uniform accuracy bound.
Unmodified upstream tgamma has 16 identical pinned diagnostics, not a
silent pass. The tgammaf driver is silent. No arbitrary-trap claim.
