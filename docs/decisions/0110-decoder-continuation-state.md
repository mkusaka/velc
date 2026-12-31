# 0110: Check all fields of the saved UTF-8 continuation state

**2026-12-31 · Adopted**

C11 §7.29.6.3.2 and POSIX permit resuming with the same conversion state.
Musl 1.2.6 uses that state to retain the accumulated UTF-8 prefix and the
remaining continuation constraints. Velc encodes those facts differently.
The independent theorem `resume_pending` checks `unpack(pack(p)) = p` for
all payloads that fit in 15 bits, remaining counts 1 through 3, and classes
0 through 4, even combinations not reached by a valid character prefix.
It does not unfold a bounded search or require equality with musl's opaque
state bytes. Which states the C caller can supply, and the full character
and status returned by the decoder, are outside this round-trip theorem.

Keep the proof outside the library. The driver compares the extracted
`Pending`, `tag`, `length_tag`, `pack` and `unpack` with the shipped text.
Lean uses the previously checked marker to eliminate the inactive branch
before evaluating the masks. It checks the round-trip theorem using only
standard axioms. In addition to the two payload controls, the driver must
reject an unpacker that restores class 2 instead of class 1 and a packer
that writes the tag for two remaining bytes when three remain. Both mutations
change the compared Rust and violate `resume_pending`; neither changes
source in a shipped object.

Early trials left scalar tag, mask, or marker reductions open or hit
Lean's simplifier recursion limit (52918573385, 52919638677, 52920633847,
52921328689, 52922221399). After resolving the logical obligations, run
52923064075 was still refused for a deprecated lemma and an unused simp
argument, and 52923934259 for an unnecessary `try`. These are proof
development failures, not semantic controls or counterexamples. The check runs
on pushes to `work/pv-second-decoder-fields-stage*`, as part of `all` on pushes
to `work/pv-second-readers-stage*`, and by hand with `mb-resume-fields` or
`all`; routine proof scopes are unchanged.
