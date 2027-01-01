# Pending: Compose the bounded byte copies with exact padding

**2027-01-01 · Trial**

Pinned musl 1.2.6 copies the bounded prefix and zero-pads any remainder
of `n`. `strncpy` returns the destination; `stpncpy` returns its first
written zero or one past its `n` bytes. The entries retain caller views
and the destination's provenance. I14 borrows only the source prefix
through the first NUL or the bound, and n disjoint writable bytes; a
zero bound needs no accessible byte. U3 erases the loans.

O2/O3 justify scalar offsets and reads. Checked pointer addition and
range arithmetic feed the actual volatile store and padding operands;
O6 and V4 are the narrow ordinary-memory and machine premises. The
padding lift checks progress and the frame at each scalar or vector
step, including the overlapping last ARM vector. Change a stored byte,
the padding count, a C return, the weak alias and a real tail instruction
in the corresponding controls. Compare native poisoned outputs with
musl. Do not count the AArch64 result until its copy windows and input
mask also have a checked bridge. The first combined run found that the
shared scanner's wide byte adapter needed the same invariant mask; the
next Arm trial rejected only the source import ordering, not the copy
proof. O6 is used for the volatile-store premise because step 125 already
names O5 for static path literals.
