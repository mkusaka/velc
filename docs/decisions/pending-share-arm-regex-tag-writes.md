# Try sharing regex tag writes only on AArch64

**2027-01-02 · Adopted for handoff**

The [both-target trial](pending-share-regex-tag-writes.md) saved 332
executable bytes in each layout on AArch64. Keep the existing inline
parallel writer and the exclusive slice in the backtracker on x86-64;
sharing failed the speed gate there. Limit the cell-slice writer to
AArch64, with the existing inline empty-tag check. No trust or C entry
change is intended.

The scoped native AArch64 run 53252607360 saved 332 executable bytes
in both layouts, without changes to read-only, writable, BSS or unwind
size. The file-backed default link went from 68,880 to 68,548 bytes
(musl 52,132), and alternate from 68,884 to 68,552 (musl 52,140).

Each scoped native timing run passed all 28 rows of the joint gate.
On AArch64 the largest median loss was nested matching in each layout:
+1.66%/+7.84 ns default, +2.06%/+9.65 ns alternate. It remains slower
than musl in those rows. Native x86-64 run 53251798839 confirmed a
byte-identical regex object and static archive (largest paired ratio
+1.59%, +2.33 ns); consolidated run 53252613833 passed the same paired
and behavioral checks.

Native scope: x86-64 verify 53251803903, AArch64 verify 53252097308,
native static caller behavior, and differential plus shipped
corpus replay. The 3,314 source-attributed verdict and assumption rows
are unchanged. No proof was added to the ordinary tag writer and no
new unsafe operation or trust premise was introduced. This is not full
landing CI.
