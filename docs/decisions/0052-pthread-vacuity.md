# 0052: Keep concrete witnesses for the pthread attribute contracts

**2026-12-31 · Adopted**

The general SMT replay could not establish precondition satisfiability for
many pointer and permission arguments. We tried constructing inputs in Verus
instead of asking an SMT model finder to invent a typed writable slot.

`verification/vacuity-pthread.py` checks the 41 pthread attribute entries
with a Verus-proven property in `docs/porting/proof-map.tsv` on each CPU. Each
copy calls the unmodified entry on actual Rust values. For raw output slots
it uses the pinned vstd allocator contract and converts its permission to a
typed `PointsTo`; it releases the slot after the successful witness. No
`assume`, fabricated token or executable object is added to the library.
This is a witness to the Rust contract, not to C ABI erasure, POSIX validity
of null values permitted by the Rust model, or real startup provenance.

The check then inserts `ensures false` separately into each original function
and requires a postcondition error at that clause. A null pointer supplied
with permission for the allocated slot must fail its precondition at the
call. Compiler errors and failed checks elsewhere do not count.

Run 52861086994 passed 41/41 on each CPU and the wrong-pointer control on each.
Measured time including imports was 47.0 s on x86-64 and 97.6 s on AArch64
with at most four workers. This gives concrete precondition witnesses for 35
of the 63 AArch64 entries whose initial SMT witness query returned unknown.
The other 28 are not proved contradictory; they still need witnesses.

Keep on demand on native Linux: `python3 verification/vacuity-pthread.py
--verus VERUS_DIR --out SCRATCH`. This is not a check that every postcondition
conjunct is nontrivial or that all valid caller states reach a normal return.

Evidence: run 52861086994 at
`0ccefe0dfb990e02817c0fc4d2dd65f880338239f720a7a78872cacfc3a55805`.
