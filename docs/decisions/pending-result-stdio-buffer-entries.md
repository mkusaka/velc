# Pending: Bind FILE buffer-window entries to the actual fields

**2027-01-02 · Trial**

The step-127 table lists 152 distinct stdio names whose results are not completely checked, on both CPUs. `velc_c` has more names as a source unit, but groups unrelated floating-point, callback, concurrency, and kernel obligations rather than a common caller-state problem. Start the FILE group with the serialized buffer-window operations; leave scanning, locking, and I/O transport out of this slice.

The caller lends the actual Buffer or flags field at its ABI offset. `__freadptr` writes the actual size cell only for a nonempty read window and returns the proved unread cursor, without extending the borrow to a later stream operation. `__freadptrinc` advances that cursor by the smaller of the request and unread count. `__fseterr` preserves all other flag bits; `__fpurge` closes both windows and returns zero without changing capacity. Preserve the public weak `fpurge` identity.

Require native parity and exact objects on both CPUs. Mutate the actual size store, returned cursor, skip count, flag operation and write-window closure; none should verify. Extend the archive and DSO owner checks rather than inferring the weak entry's proof from its spelling. The first native compile could not infer the flags word type after ghost erasure; supply the actual `u32` field type explicitly.
