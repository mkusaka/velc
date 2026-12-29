# Binary32 and binary64 floating remainder

The actual finite arithmetic computes exact integer residue by consuming
up to 11 exponent bits per iteration. Verus proves the residue invariant
against the exponent-scaled mathematical modulo, effective exponent and
shift bounds, exact representational renormalization, and dispatch for
invalid, exact zero and ordinary operands. No guessed floating approximation
is substituted. Native SSE implements the pinned exceptional and signed-zero
effects; those instruction semantics, C ABI and float bit transport are
trusted. Arithmetic checks are not a proof of traps or arbitrary hardware.

check.sh compares same-object statically linked binaries and a candidate-owned
DSO under pinned musl. Set VELC_FMOD_IN_ARCHIVE=1 or VELC_FMOD_DSO to check
an integrated build. All 240,000 per-run observations compare result bits
and sticky MXCSR/x87 state, including cartesian edges, NaNs and all four rounding
modes, masked exceptions and DAZ/FTZ both off or both on. Standalone verifier
and ordinary objects are identical. negative.sh checks that deleting one
position in the real modular step is rejected before code generation.
No long double or unmasked-trap claim.

bench.c uses actual owned DSO symbol calls, matching native loader, CPU 0,
seven paired repeats. In the wide exponent gap case (1998; ns/call), velc
734 vs musl 6815 and velc 776 vs glibc 660 in separate paired runs. Velc
is slower than glibc in other sampled profiles too (14.4 vs 8.5 for the
small-to-medium ratio mixture). Exact profile definitions and samples are
in benchmark source and CSVs; no full performance parity claim.

apply.py integrates into a separate checkout already containing sqrt.
It adds the standalone module, SDK declarations, ABI inventory, regression
and negative test, proof ledger, evidence requirements and only this
overlay's reviewed pin deltas. It writes a preview unless supplied
--write-reviewed-pins; other pending pin differences are not silently approved.
