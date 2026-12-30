# Native binary64 sin and cos, whole-range test evidence; proof gaps remain

Rust translation of the pinned musl v1.2.6 musl/FreeBSD SunPro/SunSoft
implementations, native scalar SSE2 effects, no forwarding/linking to any
other C runtime. Sources: sin.c, cos.c, __sin.c, __cos.c, __rem_pio2.c,
and __rem_pio2_large.c (only its precision-1 binary64 path and the first
66 2/pi limbs are needed). Source commit and hashes are in
UPSTREAM-SHA256; preserve LICENSE-SUN and copyright notices.
Intermediate add/subtract/multiply/divide and selected integer casts
are explicit instructions to retain the pinned non-FMA floating
operation sequence under the caller's rounding modes.

Small input kernels and medium reduction use the pinned elementary
algorithms including cancellation correction. Large input reduction
uses the actual multi-limb Payne-Hanek path, including recompute,
carry/convolution and final double-double reconstruction. No input-size
short circuit to a host or small-argument-only substitute. A fixed-point Machin/floor-sum certificate covers all finite binary64
significands and proves there can be no zero-residue/oversized-recompute
case under the reviewed exact-dyadic reducer refinement. See
REDUCER-CERTIFICATE.md. Defensive guards remain; an instruction-level
Verus proof of that refinement is not yet available. Do not describe the entire reducer, floating
polynomial, approximation error, or IEEE hardware/FFI semantics as
proved. Verus checks actual magnitude/quadrant selectors, exact normalized
first mantissa, large scaling index bounds, initial table windows and
recompute workspace growth bounds; it does not check numeric reduction
accuracy or the instruction-level connection to the universal workspace certificate.

`bash check.sh` verifies source with Verus, object byte identity,
Clippy, two exact static/dynamic symbol attributes and a 161,600-call
same-object static + own-symbol DSO matrix. `bash strict.sh` runs
2,445,568 observations each against exact musl with no hosted C runtime
fallback, zero observed output bit, MXCSR/x87 flags, and errno
differences. Corpus includes full-range raw binary64, stratified huge
exponents, direct/medium thresholds, signed zeros, tiny/denormal inputs,
NaNs and all four rounding directions with masked exceptions; DAZ and
FTZ tested paired both on/off. These are finite tests, not a guarantee
for unmasked traps or all encodings.

`observe.c` and `oracle.py` add owner-checked glibc differential and
445-decimal-digit mpmath analysis, including huge multiples of pi/2.
Observed largest difference from the independent oracle is 2 adjacent
representations, in 3 of 4,960 oracle cases per function; pinned musl
produces the same bits as this port on that corpus. This is not an error
bound or proof of correctly rounded trig. Glibc differed bitwise on
1,644 sin and 1,634 cos cases. See oracle.txt for exact counts.

The overlay is a review candidate; it is not evidence of full target
libm completeness or a discharged hardware-refinement proof obligation for the full reducer.
