# 0217: Check the rand48 initializer before the first call

**2027-01-01 · Adopted**

The rand48 harnesses replaced the global state before observing it. A build
with an initial increment of zero instead of eleven could pass. Keep the
existing arbitrary-state checks and add a branch with no preceding seed,
configuration change, or draw. First `seed48` saves musl's initial seed and
preserves the initial multiplier and increment. Each draw, including
`drand48`, observes the initial image before consuming the arbitrary result
of the proved recurrence. A zero-increment initializer is a control at both
first-use assertions.

The reference is musl 1.2.6 `src/prng/__seed48.c`, not a value read from velc.
The existing assumptions on C storage, serialization, and the native
subtraction instruction stay in scope. Only the checking build changes.

Check the other complete bounded rows that read state. The AIO getters read
only the caller's record; `pthread_getconcurrency` returns a constant;
`getpid` reads the syscall reply, not a cache; and `issetugid` and VM page
alignment read modeled kernel startup metadata, not a libc-owned default.
The other complete wrapper choices read their arguments and native replies.
The mutex probe caches, multibyte internal state and unseeded `rand` were
already outside complete credit. No further overridden initializer was
found in the complete rows.

The full local gate fixture still fails its musl-bug comparison on the
unmodified step-126 tree; the bounded assertion checks and mutation-anchor
checks pass. This change does not alter that fixture.
