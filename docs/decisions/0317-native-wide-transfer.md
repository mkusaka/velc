# 0317: Compose wide transfers with the owned byte copies

**2027-01-03 · Adopted**

Use the emitted entries rather than adding a second Rust byte-copy model.
`verification/asm/wide_transfer.py` checks both wrappers in the split
archive and owned interpreter on AArch64 and x86-64 and checks omission
from the x86-64 hosted DSO. Over all 64-bit counts the unsigned guard
forwards exactly the range 1 through `isize::MAX / 4`. Its scale passes
exactly four bytes per word. The zero path returns the input destination
without accessing either buffer. The two distinct call targets are checked
before composing with the V3 byte-copy results and termination.

`wmemcpy` needs disjoint valid spans; `wmemmove` copies from a single
original snapshot even for shifted or identical spans. The frame and
result concern the byte representation, including the complete four-byte
word, not Rust pointer provenance or any musl behavior for impossible
positive extents. The static linker and x86-64 loader premises are V17.

Wrong guard and scale immediates must give SAT. Swapped relocation symbols,
wrong addends, shifted branch/GOT targets, moved exports and duplicate
archive index rows are independently refused. `tests/wmem/transfer-frame.c`
compares against pinned musl with read-only source, page guards, fresh
storage, exact destination and both directions of overlap. No runtime
source or public owner changes.

Adopted with run 53350877863 (and 53352957297 for the direct profile): full Verus,
the refusals above and the guarded comparisons on both CPUs; objects identical.
