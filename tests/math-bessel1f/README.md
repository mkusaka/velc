# Native binary32 order-one Bessel ABI
The pinned musl v1.2.6 SunSoft float conversion is **mixed precision by
design**: j1f/y1f use binary32 kernels (sinf, cosf, fabsf, logf, sqrtf),
coefficient polynomials and results, but the shared large-argument
phase-composition routine declares binary64 temporaries. This is not
forwarding to the binary64 j1/y1 functions, nor to host libm.
Narrowing those phase temporaries would change native outputs: for y1f
with input raw 0x7ef68257 (nearest), narrowing the phase sign-helper
operands yielded 0x1f92b903, not pinned 0x1f92b902. That candidate was
not kept.

The two actual table callers use the existing verified binary32 band
thresholds. Both first phase operations select the Y-family sign flag;
the final phase uses the original input sign flag. Real Verus helpers
prove those branch choices and preserve every remaining bit. The
negative replaces the final phase's condition and verifies that no
object is produced. Numerical arithmetic, fenv, physical loads and ABI
are reviewed/native-tested, not mechanically proved.

Four native runs from one C object and same unchanged PIE matched
480,000 raw value/status/errno records each: signed zero, y1f poles,
subnormals, NaNs, huge finite inputs, coefficient edges, roots,
four RC modes and varied SSE/x87 state. Traps masked. Both stock named
drivers are silent and exit zero on all four paths; functions are
strong/default ELF exports. Six existing public text sections and
three private common sections remain byte-identical, and prior three
strict raw comparison gates still reproduce.

Independent mpmath 1.3.0, 170 decimals, 828 finite-domain samples,
2^-60 <= |x| <= 65536. Max |error|/max(1,|ideal|) is 1.46e-7
(j1f) and 2.82e-7 (y1f). Very near the y1f pole the absolute max is
1.93e9 because the true magnitude grows without bound; near zeros
the distance can instead exceed 10^6 encoding steps. Not a guarantee
of correct rounding or global accuracy.

Regenerate: python3 crates/velc-bessel0/regenerate-float1.py MUSL_SRC CONFIGURED_BUILD
