# Verify the AArch64 number-selection adapters without changing their instructions

**2027-01-01 · Trial**

`fmax`, `fmaxf`, `fmin` and `fminf` each call a single scalar instruction.
The adapter proves that normal operands and infinities are selected in
numerical order, under H5. Zeros, subnormals, NaNs and effects are outside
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
