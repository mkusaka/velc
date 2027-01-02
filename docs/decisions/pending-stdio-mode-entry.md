# Pending: Prove the executing stdio mode parser entry

**2027-01-02 · Trial**

`__fmodeflags(const char *)` is a static ABI entry with one unrestricted parameter. It may start within a readable object, including at its last byte if that byte is zero. The contract needs initialized, unchanged bytes only through the first NUL; there is no second pointer and no disjointness requirement. The `freopen` path supplies the same string loan; its FILE and kernel operations remain outside this proof.

Connect the exact incoming pointer to `Text::known` (I1), return the flags from the existing `ModePlan`, and reuse the scan's remaining-length measure. U3 erases the loan. The native fixture compares against pinned musl on guard pages including the empty string, all nonzero first bytes, ignored options, and a full page, and checks the archive and DSO visibility and errno frame. Require wrong-pointer and wrong-result refusals at the entry and exact emitted objects on both CPUs.

Considered the FILE status aliases first. Their ELF owners take the stream lock, including the spellings ending in `_unlocked`. A raw serialized-field proof would not discharge those owners' obligations. Leave those public entries partial.
