# Proven fixed-width mantissa alignment

The live Big left shift establishes every output limb. Below the whole
limb displacement it is zero; otherwise it is the lower fragment of
the current active source limb OR the higher fragment of its previous
neighbor. The fragments are the exact low and high words of the
widened shift by the remaining 0 through 63 bits. Source indices
outside the active prefix are zero. This includes fully shifted-out
inputs and a final spill clipped at capacity versus retained inside
it. Returned length is canonical with all remaining backing words
zero. Negative shifts are handled by the existing outer zero return;
the proof helper takes nonnegative shifts.

This is exact fixed-array alignment, not a theorem that all callers
avoid discarded high bits or that the quotient and fraction rounding
compose to an IEEE result. It removes an unproved alignment operation
on the shared finite quotient route without adding a trusted boundary.

The old carry-dropping mutation still machine-checked and changed 560
of 5,600 ordinary decimal records. The new invariant rejects it.
The unchanged decimal and hexadecimal gates match the pinned runtime
in static and same PIE checks, and guarded binary80 tests on 16 KiB
pthread stacks pass in both static links and under both interpreters.
