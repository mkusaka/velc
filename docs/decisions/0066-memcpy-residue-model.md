# 0066: Use integer residues for the AArch64 copy cursor

**2026-12-31 · Adopted**

`memcpy` requires stable, disjoint, non-wrapping ranges. Check the entry and
64-byte loop step of the built AArch64 implementation. Keep the entire byte
pin, decode the overlap paths, and prove the disjoint entry cannot enter those
paths. This check does not establish the overlapping `memmove` contract.

Trial 1 used the machine-byte decoder and local Z3 5.5.0 with 64-bit
bit-vector arithmetic for addresses, bounds and coverage. The disjoint-only
fixture run exceeded its 30 s timeout on that host. CI instead uses Z3 4.16.0
from the pinned Verus bundle. The AArch64 full-wrapper budget is 60 s.

Trial 2 uses linear integer expressions for register congruences. ADD, SUB,
and MVN preserve congruence modulo 2^64. Unsigned comparisons, sizes and
access offsets use the least nonnegative residue; the alignment mask uses
the exact low bits. Range premises use mathematical non-wrapping ends.
Shifts, mixed-width arithmetic and data-dependent address calculations are
not inferred. This representation is exact for the decoded subset, and does
not restrict the range of input lengths or addresses further.

The archive and DSO fixtures, including wrong tail, overlap branch, store
and stride controls, took 0.81 s total (0.62 s user CPU). The controls each
made the corresponding check SAT and failed the byte pin. Adopt this
encoding rather than the address bit blast; keep the existing pinned Z3
bundle and no new tool dependency. Revisit if emitted address calculations
leave the decoded subset or if measured total CI time exceeds budget.

Evidence: [`verification/asm/memcpy_arm.py`](../../verification/asm/memcpy_arm.py),
including negative controls, and the scope in the
[machine-code readme](../../verification/asm/README.md).
