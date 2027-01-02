# 0258: Widen the buffered ASCII prefix of a wide line

**2027-01-02 · Adopted**

The wide line loop re-entered the character reader for every ASCII byte,
even when the buffer already held a line. Widen the buffered prefix up to
the reserved terminator slot, newline, or first non-ASCII byte. Orient once
when a character can be read, and use the same decoder for refill and
non-ASCII. Keep the existing buffer, FILE lock, and decoder boundaries.

Trial 53256966621 improved both file rows but Verus could not establish the
last-byte postcondition for two exits. The next trial, 53261063455, gave the
newline invariant its own trigger and removed repeated orientation on the
fallback. It verified on both CPUs and matched 1,056 guarded x86-64 records.
The Arm parity fixture did not link its reference until the gate added the
compiler runtime for binary128. The trial's Arm file row fell from 710/712
to 608/604 ns versus musl 670/667. One unrelated x86 static dlsym row moved
in the broad link. In 53263462883 it did not recur in both layouts;
guarded static and owned PIE parity passed on both CPUs, and all 11
focused wrong versions were refused on each CPU. One unrelated Arm
qsort row moved in the broad link. The x86 matrix stopped because the
boundary allowlist still named the old decoder function; transfer the
existing exemption to the renamed decoder without adding another.

The prefix contract covers destination bounds, initialized widened values,
and the reported newline. This is not an end-to-end FILE contract. It uses
the existing stream-buffer invariant, single-operation ownership, and C
caller memory assumptions in `docs/assumptions.md`. Check that accepting a
non-ASCII byte or reading past a newline is refused by the prefix proof.
