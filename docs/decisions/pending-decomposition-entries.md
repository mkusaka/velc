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

The first proofs (Arm 53122134628 and x86-64 53122144844) did not reach
verification: a public contract named private arithmetic specifications.
The Arm object job (53122140170) also refused the erased argument at its
FFI lint; x86-64 matched (53122150025). The contract now names a closed
specification of the same predicate, and the lint annotation is local to
the two entries. U3 still requires byte comparison.

The remaining x86-64 candidates also have observable native floating-point
operations. Any proof must preserve those instructions, their operands and
their order, not infer flags from a proof of the integer decision.
