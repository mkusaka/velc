# 0073: Follow a single blocking lock call

**2026-12-31 · Adopted**

A Room history counts acquisitions and sleepers but cannot tell which call
acquired. The signed lock keeps the existing Room proof and records a second
history with fresh tickets for blocking acquires. A ticket moves to the
admitted set only at the checked successful exchange. A try-acquire still
contributes an ordinary, anonymous acquisition. The kernel may pick any
sleeper; the proof does not give it a queue order or a priority policy.

## Trials

The first native replay stopped at the Rust formatting gate
([52870109935](https://github.com/mkusaka/velc/actions/runs/52870109935)).
The next native and temporal trials rejected a reference/datatype mismatch
and a private result predicate, respectively
([native](https://github.com/mkusaka/velc/actions/runs/52870572520),
[temporal](https://github.com/mkusaka/velc/actions/runs/52870574545)).
Passing the ticket by value avoids a tracked mutable-reference error
([52871065364](https://github.com/mkusaka/velc/actions/runs/52871065364)).
Explicitly instantiating the minimum suffix passed 14 temporal items and
four fairness controls in 40 seconds on four workers
([52871541603](https://github.com/mkusaka/velc/actions/runs/52871541603)).
The next native trial required a type alias for the returned rights tuple
([52871545286](https://github.com/mkusaka/velc/actions/runs/52871545286)).
Registration must also prove that an admitted ticket was issued earlier
([52873890429](https://github.com/mkusaka/velc/actions/runs/52873890429)).
With that invariant the native proof reached object comparison, which
rejected six emitted proof stubs ([52875015028](https://github.com/mkusaka/velc/actions/runs/52875015028)).
Inlining the erased definitions fixed parity. Native replay
[52875504315](https://github.com/mkusaka/velc/actions/runs/52875504315)
verified 101 `velc-lock` items and matched the baseline crate, wait, stdio
and thread-sync objects on both CPUs (83 s x86-64, 242 s AArch64 for both builds).

## Scope

On a suffix where the call is still pending and no acquisition bypasses it,
assume weak fairness of release, owed wake, retries by woken contenders,
and the named call's acquisition while the lock stays free with no sleepers.
A competing acquisition can cut each free interval short. Weak fairness
is not a guarantee in that case. The theorem concerns admission
at the acquiring atomic operation, not arbitrary code using the returned key.
Bypasses must eventually stop, but no numeric bound is imposed on their
number, execution length or thread count.

In velc, an owner can release the marked lock, wake its only sleeper, then
reacquire before that sleeper retries. The sleeper runs, marks the contested
lock again and sleeps; the same two threads can repeat this. In musl 1.2.6,
`__unlock` leaves a positive congestion count and the releaser can take it
in the spin loop before the woken contender's CAS. These are source-level
schedules, not a FIFO or starvation-freedom theorem.
