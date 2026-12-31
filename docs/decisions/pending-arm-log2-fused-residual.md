# Use the fused subtraction for the Arm log2 table residual

Status: Accepted by the owner; pending integration checks.

The table path computes the rounded head `r * ih`, then its residual with
one fused rounding. The near-one path and x86-64 keep their old operations.
No coefficients, reduction intervals or approximation change.

In the Arm musl 1.2.6 reference disassembly, `log2` uses
`40055c: 1f62c0e7  fnmsub d7, d7, d2, d16` for this residual. The local
trial `237f5b4b` removed the separate `FNEG` before `FMADD`. On the Arm
paired run 52922780587 at 87.375, the median paired gain was 0.338 ns;
the trial measured 1.039 times musl, 0.345 ns slower. The linked text and
data fell from 5304 to 5300 bytes (musl 4392). Negative zero lost 0.346 ns
but remained 0.666 ns faster than musl. The x86-64 run 52923382684 emitted
the same library objects and kept linked text and data at 7649 bytes
(musl 4767). Each runner matched all 168,204 sampled results, flags, errno
and rounding-mode checks against parent and musl. Keep the instruction
among the other FP wrappers only if the emitted consumer object agrees
with the measured local form.

The [Arm scalar FNMSUB pseudocode][fnmsub] calls `FPMulAdd(FPNeg(z, FPCR), x, y,
FPCR)`. Architectural FNEG followed by FMADD uses exactly those scalar
inputs, in the same order, and the same exception handling. Neither form
negates a NaN multiplier. A NaN addend keeps its payload bits through
`FPNeg`: its sign flips in ordinary mode and is unchanged with alternate
handling (`FPCR.AH=1`, if implemented). Both forms subsequently apply the
same fused NaN selection, signalling-NaN quieting and default-NaN rules.
Upper vector lanes, including merging mode, are not part of the scalar
contract. The `log2` caller dispatches NaNs and infinities before this
path. Its reduced value and positive inverse coefficient produce a
finite residual argument and rounded head; it does not pass a NaN here.

Assumption FP1 records the ISA boundary, not a floating-point proof.
The AArch64 math suite compares the source wrapper against the two
instructions in all four rounding modes, including NaN samples with and
without default NaNs, and rejects substituting FMSUB. This tests scalar
result bits and sticky flags; it does not prove the ISA. The shared
Lanczos coefficient layout in this bundle is independent of the boundary.

[fnmsub]: https://developer.arm.com/documentation/ddi0602/latest/SIMD-FP-Instructions/FNMSUB--Floating-point-negated-fused-multiply-subtract--scalar--
