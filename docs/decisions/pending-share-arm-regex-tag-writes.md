# Try sharing regex tag writes only on AArch64

**2027-01-02 · Trial in progress**

The [both-target trial](pending-share-regex-tag-writes.md) saved 332
executable bytes in each layout on AArch64. Keep the existing inline
parallel writer and the exclusive slice in the backtracker on x86-64;
sharing failed the speed gate there. Limit the cell-slice writer to
AArch64, with the existing inline empty-tag check. No trust or C entry
change is intended.

Check that the x86-64 archive stays byte-identical and qualify the Arm
variant with tagged, nested and back-reference cases in both layouts.
The shared-writer AArch64 paired run 53251629023 passed all 28 timing
rows; the largest median change was alternate single-thread nested
(+1.80%, +8.46 ns). Differential and shipped corpus checks passed.
Repeat on the AArch64-only source before handoff.
