# Native exp2 and exp2f

These ports reuse the existing pinned musl v1.2.6 Arm MIT exp/expf tables
and deliberate SSE2 evaluation helpers. The pinned exp2 binary64 path uses
its own base-two scale shift, constants and subnormal correction, rather
than forwarding to exp or changing the existing scalar entry points.
The binary32 path uses that format's shared 32-element table at the real
unscaled exp2 polynomial residual.

Verus checks the actual bit classifications, index/scale construction and
special exponent adjustment. The exact separate standard-library-only
certificate checks the real polynomial obtained from the executable
coefficients and grouping via rational intervals: absolute polynomial
error is below 3.31e-20 and 2.768e-17 across binary64 half/full cells,
and below 9.945e-11 and 7.324e-9 across binary32 half/full cells.
This is not a certificate of range reduction, the scale table's ideal
approximation, actual IEEE operation rounding or flags, subnormal
reconstruction, or universal correct rounding.

The strict gate compares 1,520,000 native records per link route using
one unchanged object; it covers zeros, NaNs, infinities, exact and half
table-lattice inputs, extreme thresholds, all rounding modes, seeded
flags, occasional FTZ and DAZ, and unchanged errno. Unmasked traps are
outside this evidence. The independent diagnostic found at most one
adjacent output encoding of observable error on 40,092 finite inputs.
The original unmodified exp2 driver preserves five diagnostics also
printed by the pinned reference (and records their exact hash); exp2f's
original driver passes silently.

Run `bash tests/math-exp2/performance.sh target/velc` for optional 15-round
randomized same-CPU A/A timing. Corpora 0/1 are ordinary f32/f64 and 2/3
are subnormal output f32/f64. Report the output digests and distribution,
not just the median: a verified classification reordering did not produce
a convincing ordinary binary64 improvement and is not in the release.
