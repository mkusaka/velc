# 0096: Reach the verified x86-64 spin-unlock call with a native witness

**2026-12-31 · Adopted**

A false postcondition is refused for the unchanged `pthread_spin_unlock`
body (52877333885, 23.4 s), but neither generic SMT feasibility nor a
conditional call from `spin_wait` establishes reachability. `spin_wait` has
no termination proof, and minting a `Holder` by assumption would be circular.

Use a scratch Rust wrapper that uses the existing trusted C-entry bridges,
tries the lock, and can return zero only by calling the actual verified
unlock with the acquired `Holder` and corresponding `Comer`. Compile that
same checked wrapper to a scratch object and call it from C on a spinlock
initialized by the library. On an unlocked word the native wrapper reaches
the checked call and leaves the word free. With the lock already held by the
caller it reports busy, preserves the held word, and does not reach unlock.
No new trusted proof bodies or ghost assumptions are introduced.

Run `python3 verification/vacuity-spin-call.py --sdk SDK --verus VERUS_DIR
--out SCRATCH` on native x86-64. Run 52879065115 checked the one selected
wrapper proof, reached the native free-lock call, refused the held control,
and rejected the original body's false postcondition in 29.5 s. A scratch
fixture showed that Verus timing rows can include skipped functions; the
wrapper gate checks the exact selected scope and one verified obligation,
not only timing-row success flags.

Keep as an on-demand combined native and proof witness. This establishes one
reachable caller under the existing bridge assumptions; it neither proves
those bridges independent of the implementation nor proves all spin-lock
callers, alternative executions, fairness or machine memory ordering.
