# Paired GNU trigonometric calls

These release gates exercise a single native argument reduction per pair.
The pinned musl `sincos` and `sincosf` use their own thresholds, and their
narrow-before-negation choices can differ from invoking `sin[f]` separately
in directed modes. They are not interchangeable implementations. Both output
pointers must be valid writable pointers; when equal, cosine remains after
the two writes. The strict test independently resets flags before the alias
call, and does not compare implicit structure padding.

The actual initial binary64 route, magnitude and quadrant, and binary32
route, forced tiny arithmetic, small-quadrant phase and final quadrant are
checked in Verus. Reduction uses the existing owned kernels and their
existing resource bounds/certificates. This addition does not change the
scalar `sin`/`cos` entry-point sources. SSE arithmetic, pointer validity,
hardware exception behavior, and all-output numerical rounding are not
proved here. The strict parity gate compares masked flags, including sampled
FTZ and DAZ states; it does not claim unmasked-trap ordering.

The separate finite-value oracle uses high-precision mpmath, an independent
dyadic quantizer, and reports observed deviations instead of asserting
universal correct rounding. Under standard non-FTZ/DAZ conditions, one
observed replay had exact binary32 nearest, binary64 nearest within one
adjacent representation, and all directed results within two across the
sample. Existing sine/cosine drivers also run unchanged.

After building, run `bash tests/math-sincos/performance.sh target/velc` for
an optional same-CPU 15-round shuffled comparison and musl A/A controls.
Corpora 0/1 are ordinary f32/f64; 2/3 are large f32/f64. Report the digest,
medians and IQR, and do not treat dissimilar glibc outputs as equivalent.
Observed large f32/f64 medians were 66.3/99.5 ns paired vs 134.1/175.3 ns
from two owned scalar calls, with matched digests on this RN corpus. They
were 86.0/128.6 ns for pinned musl and 88.5/132.9 ns for that A/A copy. This
is not evidence for general glibc-class performance.
