# 0058: Check TLS spills as disjoint intervals

**2026-12-31 · Adopted**

The interpreter's dynamic TLS resolver must preserve registers across a
helper call even though that call uses an ordinary C ABI. Its frame contains
scalar registers, wide registers, and on AArch64 a saved flags word.

Tried storing each register symbolically into an SMT array indexed by its
stack address and comparing the resulting reloads. The x86-64 fixture did
not finish in 15 s. The x86-64 frame base had been expressed as the difference
of two full virtual addresses even though dynamic alignment only changes a
few low bits.

Use the equivalent relative frame base: subtract the known allocation and
then the padding masked out of the stack pointer. Check that every spill
interval lies inside the frame, intervals do not overlap, and every reload
uses its own size and address. The helper's preservation of those slots is a
premise of either encoding; the address equality is not a premise. This gave
UNSAT on the two resolver fixtures with the static-offset, dynamic-offset
and reload mutants SAT. Changing the linked call target was rejected
separately. Local reference runs took 0.65 s on x86-64 input and 0.34 s on
AArch64 input (including all controls); no heavy source build was needed.

An array would be useful for a wrapper that relies on overlapping stores or
mixed-width recombination. Here no register relies on overlap. Keep the
interval model unless a future ABI change needs one of those effects. The
model does not infer effects of the C helper or the validity of TLS records.

Evidence: [`verification/asm/tlsdesc.py`](../../verification/asm/tlsdesc.py)
and the linked DSO controls described in the
[machine-code readme](../../verification/asm/README.md).
