# Private cooperative cancellation tickets (Linux x86-64)

This is not pthread_cancel. The ticket API stays hidden; it adds no signal
delivery, interrupted waits, async termination, or new pthread_t rules.
No ticket API accepts or reads a caller-provided descriptor pointer.

A running velc-created joinable worker may opt in by obtaining its own
process-local nonzero ticket (repeated registration returns the same
ticket). The 16-slot registry is deliberately bounded; 0 indicates
ineligibility, mask error, exhaustion, or fork-child refusal. Numbers
are monotonic and never wrap or recycle within a runtime. This is an
internal lifetime handle, not a secret or cross-process capability.
An exact-match live request returns 1 on first posting, 0 on duplicate;
no match/ineligible returns -ESRCH, mask errors return negative errno.
Request posts a pending bit only; the explicit cooperative checkpoint
still decides whether to call pthread_exit. A join already waiting for
the running worker does not suppress otherwise valid requests.

The lock protects only the table and the short atomic operation on a
matched descriptor. No allocator, TCB lock, syscall wait, public function,
callback or second lock is taken under it. Signals are blocked before
entry; this is not an async-signal-safe API. It stores only self-issued
provenance. Exit marks the gate closed and removes the exact entry before
user cleanup, TSD callbacks, phase publication, kernel clear-TID, or
detached self-unmap. The request cannot reference the mapping after it
releases the lock. A detach racing a request can observe either side of
the atomic phase check; after detach completes, the target is declined.
The retiring worker still owns the mapping until retirement completes.
Failed clone and not-yet-launched workers never enter user code, initial
main lacks the started-worker gate, and joined/recycled mappings cannot
make an old ticket identify a new worker. A registered exit whose
signal-mask operation unexpectedly fails terminates the process rather
than leave a stale registry pointer.

Native fork/_Fork child sets the process-local veto before application
signals resume, without acquiring or touching copied registry storage.
The veto is inherited by all descendants via these calls and permits
no new tickets until exec. It is intentionally not a PID comparison.
Raw application fork/clone and access from a vfork child are outside
this runtime contract. Atomic/lock/provenance/clear-TID/teardown ordering
are reviewed trust boundaries, not Verus-verified concurrency.

Verus checks the executable bounded first-match search (including proof
of absent-key refusal), eligibility, monotonic issuance arithmetic,
retirement of all matching slots without changing any others, and the
pre-lock fork veto. The surrounding exclusivity argument is documented
above, not counted as a mechanically verified whole-lifetime theorem.
Three executable mutants must fail before object emission in `negative.sh`.
The mutant in `verification/mutants.py` skips the last slot of the scan. The same C fixture runs native static ET_EXEC and static
PIE, with a worker poster, exact cancellation sentinel, stale/recycled
tickets, teardown callback, detach refusal, and concurrent live-worker
_Fork refusal. The ordinary dynamic TCB smoke gate is separate; hidden
ticket entrypoints cannot be linked by a DSO consumer.
