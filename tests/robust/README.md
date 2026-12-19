# Owner-death recovery on Linux x86-64

Ordinary, recursive and error-checking POSIX robust mutexes use a kernel
robust-list head in the owning thread's TCB. The pending node brackets lock
ownership transfers. On a thread exit, cleanup handlers and TSD run first;
abandoned locks are marked and waiters woken before stack/TLS unmapping.
A detached thread retains its own mapping if Linux refuses to unregister its
list. Upon fork, the child resets its local list; it must not abandon the
parent's still-live shared locks. Combining robust with PTHREAD_PRIO_INHERIT, PRIO_PROTECT and
asynchronous pthread cancellation are not implemented.

One project-SDK C object runs in eight native parent/child combinations:
static binaries and the same unchanged PIE alternating its interpreter.
Independent executables share only a private memfd with process-shared locks.
The owning child terminates via _Exit while holding several locks; Linux,
rather than a mock cleanup hook, supplies OWNER_DIED. Tests distinguish
consistency repair from permanent invalidation, repeated owner death, removal
of interior list nodes, recursion, normal/detached thread returns, and a
non-owner trying to repair a mutex. Separate candidate-only gates exercise
the post-fork reset and an actual child-local kernel policy rejecting robust
registration: locking fails without changing errno or the mutex.

Executable proofs cover owner/status classification, preservation of owner
and wait bits on repair, release consequences, node/TCB bounds, exact ABI
offset and the rule preventing detached-stack unmapping when unregistration
fails. C pointer lifetimes, atomics, kernel list processing (including its
bounded walk), wakeup progress and system call/assembly semantics are not
proven by these contracts. No wait-freedom or full-scheduler claim.
