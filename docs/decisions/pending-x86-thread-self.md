# Verify the x86-64 current-thread accessor, not the cleanup stack

**2027-01-01 · Trial**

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

The `current` call is not the only obligation in `_pthread_cleanup_push`
and `_pthread_cleanup_pop`. They mutate the current record and the
caller's stack node; `pop` also runs a C callback after unlinking. A
nonzero aligned address does not establish those permissions, initialized
contents or callback effects. Leave these entries unmodified and do not
change their verdicts. A later proof needs to connect the current-thread
record's permission to those actual field accesses, separately from the
C caller's node and callback contracts.
