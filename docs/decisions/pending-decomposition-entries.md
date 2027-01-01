# Carry the C output right into floating-point decomposition

**2027-01-01 · Trial**

`modf` and `modff` now take the exclusive right to the one C output object.
They use the existing H1 bit casts and the checked integer split, and carry
its truncation and sign properties through the write and return. The pointer
need not name initialized storage. The caller's right and erasure are I33
and U3; no new trusted executable body is needed for this part.

The two wrong versions store the fractional component rather than the
integral component and must fail their entry postconditions. The earlier
representation controls were scheduled twice; each still runs once.

The remaining x86-64 candidates also have observable native floating-point
operations. Any proof must preserve those instructions, their operands and
their order, not infer flags from a proof of the integer decision.
