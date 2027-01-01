# 0150: Verify the AArch64 number-selection adapters without changing their instructions

**2027-01-01 · Adopted**

`fmax`, `fmaxf`, `fmin` and `fminf` each call a single scalar instruction.
The adapter proves that normal operands and infinities are selected in
numerical order, under H9. Zeros, subnormals, NaNs and effects are outside
that value contract. The unmodified instructions still handle those cases.
Returning the first operand unconditionally is a wrong version of each
adapter. The `fdim` comparison and subtraction and the other binary
arithmetic operations are not part of this claim.

A small AArch64 FADD trial (53151639823) compared Verus/rustc objects and
refused a wrong return at the postcondition. That trial establishes the
pattern, not an arithmetic result contract for production FADD. The cosh
certificate still uses the same operands, constraints and instruction
strings for its arithmetic; the reviewed source hash includes the move
of the common instruction expansion.

After merging step 118b (`80ed71b0`), native verification passed on AArch64
(53155656856) and x86-64 (53155668433). All four Arm wrong versions failed
at the changed adapter's postcondition (53156044528). Native object pairs
against step 118b were identical (53155662403, 53155674110), and assembly
checks passed (53155989872, 53155679651). Plain Cargo and negative controls
passed (53155679634, 53155683688). The proof map records proved safety and
partial results for these four AArch64 entries, not full IEEE refinement.
