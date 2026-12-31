# 0095: Witness the proved spawn attribute and action-list contracts

**2026-12-31 · Adopted**

The SMT sweep returned unknown on precondition feasibility for ten spawn
entries, including a pointer into the action-list struct. Reuse the pthread
harness's native Verus imports and make real tracked permissions in a scratch
copy of the unit. The fourteen attributes plus `posix_spawn_file_actions_init`
are selected by the existing per-CPU proof map; the rest of spawn is not covered.

A valid `Attr` or `Sigset` is constructed directly. Output permissions come
from initialized or uninitialized data as required by each contract. For the
action-list initializer, split the head pointer permission out of a live
allocation, preserving its provenance and allowing the entire 80-byte list.
Return the memory via the original allocation token. These are witnesses of
Rust preconditions, not POSIX argument, ABI, or lifetime evidence for C callers.

Add `ensures false` on its own line for each original body and require the
Verus diagnostic at that primary span. A wrong pointer must be refused at
the caller's precondition. A second change replaces only the final success
or ENOSYS return with -1 and asks the unchanged return contract to reject it.
This checks that each return condition constrains the selected path, not that
every postcondition conjunct is necessary.

Run `python3 verification/vacuity-pthread.py --spawn --verus VERUS_DIR --out SCRATCH`.
Trial b6a5cbb2 supplied all 15 witnesses, refused all false postconditions,
and refused the wrong pointer in 32.3 s on x86-64 (52865483517) and 83.4 s
on AArch64 (52865805264), including four-worker verification and import setup.
Ten previously unwitnessed rows on each CPU are covered. Run 52867673146
repeated all witnesses, required the primary error spans, and rejected both
mutants for all 15 entries in 28.9 s x86-64 and 105.6 s AArch64. It also
reran the 41 pthread cases under the stricter span check (32.8 s/123.1 s).

Keep on demand until a native CI job can reuse its imports. Revisit the
remaining entries with manual witnesses or a verifier-side check of the
caller precondition rather than treating SMT `unknown` as contradiction.
