# Pending: Bind FILE buffer-window entries to the actual fields

**2027-01-02 · Trial**

The step-127 table lists 152 distinct stdio names whose results are not completely checked, on both CPUs. `velc_c` has more names as a source unit, but groups unrelated floating-point, callback, concurrency, and kernel obligations rather than a common caller-state problem. Start the FILE group with the serialized buffer-window operations; leave scanning, locking, and I/O transport out of this slice.

The caller lends the actual cursor, Buffer, or flags fields at their ABI offsets. `__freadptr` reads only the two cursor cells. It writes the actual size cell only for a nonempty window and that cell may be in caller-provided backing storage. The native read-window fixture exercises this alias. The returned cursor does not extend the borrow to a later stream operation. `__freadptrinc` advances that cursor by the smaller of the request and unread count. `__fseterr` preserves all other flag bits; `__fpurge` closes both windows and returns zero without changing capacity. Preserve the public weak `fpurge` identity.

Require native parity and exact objects on both CPUs. Mutate the actual size store, returned cursor, skip count, flag operation and write-window closure; none should verify. Extend the archive and DSO owner checks rather than inferring the weak entry's proof from its spelling. The first native compile could not infer the flags word type after ghost erasure; supply the actual `u32` field type explicitly. Like the existing FILE-field proofs, use numeric offsets in Verus and assert their equality to `offset_of!` in compile-time layout checks. Instantiate the read-window invariant at the new cursor explicitly: the owner and provenance are unchanged, even though the unread range starts later.

Step 129 retains the independent native Kani checks from step 128. Pass erased loans to the same executing entries and retarget the wrong size and error-bit stores to their checked implementations. Keep the symbolic cursor image, output and stream frames, errno, the purge control, and the existing named assertions.
