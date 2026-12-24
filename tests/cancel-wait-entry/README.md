# Pending deferred cancellation on entry to condition and semaphore waits

The x86-64 musl v1.2.6 reference is Git commit
`9fa28ece75d8a2191de7c5bb53bed224c5947417`. For a valid condition/mutex,
the waiter checks mutex ownership and deadline nanoseconds, then calls the
hidden checkpoint *before* joining a condition queue or unlocking. The
semaphore calls the public checkpoint *before* its first try on a token;
`sem_trywait` is not itself a cancellation point. The archive binding check
distinguishes the public semaphore call from the hidden condition call.

Run `bash tests/cancel-wait-entry/check.sh target/velc` and
`bash tests/cancel-wait-entry/negative.sh target/velc` after a standard build.
The same C object is executed with fixed musl, velc static ET_EXEC and velc
static PIE. The 100 distinct cases per binary cover both private and
process-shared algorithms (on objects within one process). Cases distinguish
pre-posted/disabled/masked/no request, untimed/already-expired/invalid deadlines,
ready/zero tokens and the non-canceling try control. The condition worker owns
an ERRORCHECK mutex: main's competing trylock must return EBUSY, and the
cancellation cleanup must unlock as owner. Other checks include join result,
cleanup and TSD-destructor order, final semaphore count, subsequent mutex
acquisition, and object destruction. All semaphore errors and condition return
codes tested are compared; errno after successful semaphore operations is
deliberately not specified. The wrapped-symbol binding control is separate
from the 100 cases.

For pending requests, the matched transport is the existing private velc
thread-ticket interface versus musl's pthread_cancel. The same dynamic ELF
runs the 28 no-request controls with each interpreter; dynamic pending-request
delivery is **not tested**, because the velc transport is hidden. Full public
pthread_cancel, cancellation arriving after blocking, cancellation during
reacquisition, asynchronous delivery, genuinely cross-process scheduling,
and fairness/liveness are not established. MASKED blocking is not tested.
The preflight helper proves checked ownership before nanosecond rejection
and the accepted interval. Valid C/TCB lifetimes, atomic publication, the
actual queue, kernel waiting, cleanup and thread-exit paths are not proven by
that predicate. Existing cancellation-mode and semaphore arithmetic proofs
are reused rather than counted again.
