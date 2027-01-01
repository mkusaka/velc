# Verify the x86-64 current-thread accessor, not the cleanup stack

**2027-01-01 · Adopted for the two identity aliases**

`pthread_self` and `thrd_current` remain aliases of `__velc_self`. Verify
that this entry returns a nonzero aligned address under E13. The only new
trusted instruction is the existing `mov ..., fs:[0]`. The contract does
not transfer the thread record's ownership or permit any field access.
AArch64 uses its existing thread register and has no new Verus claim.

The first x86-64 trial (53156757424) could not name an ordinary Rust
`Thread` type from Verus. The raw-byte-pointer trial (53156910588) verified,
emitted identical Verus/rustc objects, and refused a null return at the
postcondition. The C ABI uses the same pointer-sized result and the Rust
callers that access the record still cast it to the actual record type.

The first production mutation run (53157806811) refused the ambiguous
source anchor, not the wrong proof. The anchor now selects the second
of the two target-specific `__velc_self` definitions.

The `current` call is not the only obligation in `_pthread_cleanup_push`
and `_pthread_cleanup_pop`. Both modify the current record; `push` writes
the caller's stack node, and `pop` reads it and can invoke its C callback
after unlinking. A
nonzero aligned address does not establish those permissions, initialized
contents or callback effects. Leave these entries unmodified and do not
change their verdicts. A later proof needs to connect the current-thread
record's permission to those actual field accesses, separately from the
C caller's node and callback contracts.

Native verification passed on x86-64 (53157801292) and AArch64
(53157818621). The x86-64 null-return control failed in `__velc_self`
(53158167835). Thread objects matched the group-3 tip `f13339c2` on both
CPUs (53157841832, 53159510646). Assembly checks passed (53157812554,
53159510646), as did the five native x86-64 thread link/provider modes
(53157988891), plain Cargo (53157848201) and negative controls (53157853056).
