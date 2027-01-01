# 0132: Prove the selected floating-point decomposition entries

**2027-01-01 · Adopted**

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
the two entries. The second trial matched Arm objects (53122586458), but
both proofs stopped at the exceptional-result postcondition (53122576337,
53122581626). The wrappers now show that an all-ones exponent puts the
magnitude at or above infinity before using the split's exceptional case.
The Arm format check also found the import ordering, now corrected.

The x86-64 candidates have observable native FP operations. Two inlined
const-selected bodies (H2), one per width, carry only the existing SSE
sequences; the checked entries select the operation and its operands.
The modeled native result is relational, not a deterministic function of
operands alone. The numerical effects and status flags are not inferred
from the proof of the integer decisions. Arm keeps its existing FP paths.
The first combined Arm check passed (53123404029), and both whole-object
comparisons matched the earlier float slice at
`ed1592700f7f4f5c4061b281383d7b7bd8a55428ac61a6a3f083d69cd56c310b`
(53123413797, 53123428037). The first combined
x86-64 verifier run (53123422407) rejected pattern matching on a reference
rather than on the optional exponent permission itself. The x86-64 controls
from that same source (53123741223) therefore do not count as refusals.
The next check (53123976823) rejected replacing the optional permission in
proof mode. Borrowing the inner permission updates the cell while keeping
the optional frame in place.

Initial assembly jobs stopped at the old ledger's line locations, before
checking instructions (Arm 53123985335, x86-64 53123749586). The work task
now regenerates derived tables on the runner; the inventory still compares
the complete current ledger and source and checks its wrong inputs.

The Arm and x86-64 proofs pass (53125754735, 53125760150), including
`modf[f]` on both and `frexp[f]`, `nextafter[f]`, `logb[f]` on x86-64.
The combined controls pass (53126113523, 53125777742). Whole core objects
match that same float-slice baseline (53126451525, 53125772030); assembly checks pass (53124769818,
53124779241), as do native math and ABI suites (53124787862, 53123756697,
53125314232). No emitted-object or verdict loss; the only new categories
are two Arm and eight x86-64 safety proofs. Revisit if the native sequences
change or their environment is modeled. Landing CI and review remain.
