# Native non-robust priority inheritance (Linux x86-64)

Normal, recursive and error-checking PI mutexes use the kernel PI futex queue
on contention. The uncontended owner word is the real kernel TID. Unlock
conditionally releases the fast path by CAS, otherwise asks FUTEX_UNLOCK_PI
to hand the word to a kernel-selected waiter. Private/shared operation codes,
deadline/error routing, valid cached TID and self/errorcheck decisions are
machine checked; Linux scheduling and memory-order refinement are not.
This does not claim a measured priority latency improvement. No scheduler
configuration or other process is touched. Combining PI with robust mutexes
and PRIO_PROTECT remain unsupported and fail at initialization.

Four local threads compete on each of three PI types, actually observe the
kernel WAITERS bit before releasing the first hold, and verify 8,400 protected
updates plus timeouts, ownership and recursive depth. The same application
object is compared in static and owned-PIE modes against pinned musl.
A second fixture combines two separately exec'd private programs over one
owned memfd and both providers, independent addresses, two condition clocks
and 128 rounds/clock. Running an inherited musl thread's PI list after
unmapping its original address is not used as an oracle.

If a non-robust owner dies the program is outside a supported recoverable
lifecycle: only a *robust* mutex returns EOWNERDEAD. An observed abandoned
kernel PI handoff is not treated as a successful application critical
section. Unexpected syscall-policy failures are reported, not transformed
into an unbounded synthetic success. Strict realtime deadline behavior is
tested on valid timespec inputs.

Optional repro: `python3 tests/pi-mutex/run-lock.py --old OLD_OUT --new NEW_OUT --musl MUSL_PREFIX`.
The included observed.tsv records an earlier same-host, 11-round isolated
lock benchmark; the optional portable runner re-links all four provider
archives statically and reports traces with fresh provider digests. Do not
interpret microbenchmarks as priority scheduling or real-time guarantees.
