# Binary64 floor/ceil subnormal compatibility
The pinned binary64 hardware comparison treats subnormals as zero with DAZ, but returns the raw input bits. With DAZ disabled and FTZ enabled its signed wide rounding bias and final residual subtraction can set UNDERFLOW even when the integer result is normal/zero. The native correction is isolated to binary64 encoded subnormals, with actual Verus subnormal classification and existing rounded-value selection. The original hardware operation order is used to produce status rather than writing sticky flags. No other floor/ceil normal input, float API, nearby or rint path is changed. Unmasked traps and exact hardware semantics are not formally proved.

Prior owner mismatches: 35,903 DAZ-on raw result differences and 8,606 FTZ-only UNDERFLOW status differences out of 720,000; corrected static and same PIE match the pinned results/status. Independent exact finite non-DAZ-special outputs are checked separately from pinned DAZ's raw passthrough (which is not mathematical floor/ceil). Existing standard-mask rounding replay is unchanged.

The checked subnormal predicate rejects zero; the executable x87/SSE carrier
still needs a separate native control. A real source mutation in the binary64
DAZ branch returns sign-only in place of the original raw subnormal. The
96-case native control accepts both real owners, then rejects the mutated
ordinary build using the same C object. This does not model unmasked traps.
