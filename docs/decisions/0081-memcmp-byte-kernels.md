# 0081: Separate AArch64 comparison masks from the cursor proof

**2026-12-31 · Adopted**

The built `memcmp` uses three different vector comparison blocks as well as
scalar tails. A mask can be correct while an emitted load or branch uses the
wrong offset. Check the blocks and the routing separately, using their
actual emitted instruction spans as the boundary of the decomposition.

The bit-vector trial lifts the 16-byte narrow, 64-byte weighted reduction and
128-byte XOR/OR/reduce blocks. Each loaded byte is arbitrary. The results are,
respectively, exact equality nibbles, exact equality bits, and zero exactly
when all bytes match. A small generic RBIT/CLZ lemma identifies the first
marked lane, including the sentinel in the 16-bit scalar comparison.
The block-only trial and its changed SHRN/AND/OR controls took 0.25 s locally.

The routing encoding then keeps an arbitrary first mismatch offset rather
than an array of concrete input bytes. It checks the access bounds, each
block's starting offset, the scalar final operands, and that the first
mismatch has not been skipped. Use the integer-residue cursor representation
from the AArch64 copy check. This is exact for the modeled instructions and
works even when the inputs alias; memory is only read and remains stable.
Every branch path ends in a return or an inductive cutpoint, with strictly
advancing backedges or a move to a narrower scan.

The full local archive/DSO fixture, including real byte mutants and public
entry controls, took 1.50 s (0.46 s user CPU). Keep the split to stay under
the wrapper budget, and reuse the pinned Z3 bundle. Revisit if emitted code
uses a different mask/packing sequence, instructions outside the decoder or
memory operations that remove the stable-read premise.

Evidence: [`memcmp_arm_blocks.py`](../../verification/asm/memcmp_arm_blocks.py),
[`memcmp_arm.py`](../../verification/asm/memcmp_arm.py) and their controls.
