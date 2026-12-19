Native binary32/64 C complex tanh/tan using the owned scalar kernels.
Ordered SSE2 arithmetic matches the actual pinned compiled reference,
including unordered compare, DAZ and the y-first NaN payload rule.
Live Verus tags partition the finite/NaN/infinite/large routes and
the rotation changes sign bits only. Floating instructions, ABI,
numerical error and hardware state are tested, not proved.

The same-C-object four-way comparison checks 720,000 raw results
and FP state observations. The independent 360-digit diagnosis
samples 16,733 finite-input components across the widths and functions:
no finite/nonfinite classification differences and finite distances
up to 6/8 (binary64) and 8/7 (binary32) representations for tanh/tan
respectively. These are sample results, not uniform accuracy bounds.
The pinned libc-test corpus has no named driver for these four exports.
