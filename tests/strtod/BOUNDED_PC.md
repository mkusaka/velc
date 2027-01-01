# Normal bounded binary80 under reduced x87 precision

The default pinned-musl route already fed compact normal decimal
coefficients through three positive base-1e9 x87 cells before applying the
sign, to preserve pinned operation ordering under PC24/53. The separate
large-workspace decimal route now reuses that same stage where admitted.
No reparse, retuning of PC or RC, fallback libc call, or IEEE-profile
change. Signed residue and final scale = e - 63 are delivered to the
existing x87 adapter.

The live Verus-backed admission requires a positive normalized 64-bit
coefficient, residual selector 0–3, a non-sticky source of 1–320 effective
digits, and a binary exponent −16000…16000. Exact integers in the
small/medium shortcut's adjusted radix-position window are conservatively
left on the old path. Restricting coverage to a normal window avoids
mixing this change with denormal bias and precision-sensitive saturation.
The image contract proves signed operand layout and safe scale bounds
over the widened range, and the existing cell splitter proves exact base
recomposition. A deliberately widened executable bound is rejected by
the admission contract. This is not a proof of mathematical refinement for
the entire threshold stream, pinned long-input buffer policy, machine x87
rounding/call semantics, binary80 IEEE correctness or all fenv effects.
External C input ranges, effective locales and hardware remain boundaries.

Run tests/strtod/bounded-pc.sh path/to/native/core [path/to/prior/core]
with the usual pinned local SDK/reference. Both generated seeds use the
same C object across linked reference/native/same-PIE roles. The gate
checks bytes, exact end/count, errno, fenv, unchanged control word and
retained preset exception across C/C.UTF-8 and all valid RC/PC modes;
out-of-scope reduced-PC cases are reported separately, and when a prior
core is supplied they must be byte-identical to prior on every such row.
The old scope mutation was retired when the default converter moved to the shared ring.
A 319-digit sample with large scale exercises all four frontends under a
guarded 16 KiB native pthread stack. As part of validation the existing
compact gate must remain exact. The known pinned reduced-PC saturation,
subnormal and broader workspace differences are not fixed by this patch.
