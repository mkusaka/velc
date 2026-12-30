# Condition lifetime across a broadcast and mutex reacquisition

The finite check uses two waiters, one normal mutex, one broadcast, one
subsequent destroy, a single call per waiter and no entrants after the
broadcaster takes the mutex. There is a separate run for private and
process-shared conditions. In the private run a waiter that gives up
can win its state (WAITING to LEAVING) while the broadcaster takes the lock of
the list first: the broadcaster detaches it, and it owes a count on the
broadcaster's stack. In the shared run it still owes a registration
until its final decrement, even after broadcast. The last leaver's
address-only wake may follow destruction. Each waiter can be canceled at
entry or return from its wait due to cancellation or a timeout. Cancellation
is deferred and enabled only; async delivery is not modeled. It must
hold the mutex before it returns or invokes cancellation cleanup.

The model checks no condition users remain when destroy returns, mutex
ownership at the relevant boundaries and shared count membership. It
assumes a single order of modeled steps, successful normal mutex release
and reacquisition when free, futex compare-and-queue and wake semantics,
returning callbacks and well-formed calls. A parked waiter can become
runnable on wake or error. There is no liveness claim, no sequence wrap,
single-wake selection, requeue, repeated waits, bare signal interruption,
non-normal mutex error, condition reuse or weak-memory search. A zero or
unchanged wakeup is not modeled as a distinct event. This is a check of an
abstraction of lifetimes in C7, F6 and S3, not source refinement.

Paths in the velc column are under `crates/velc-wait/src/`.

| Model action | velc source | musl 1.2.6 (`src/thread/`) |
|---|---|---|
| `Enter`, `PreCancel`, `Register`, `Release` | `standalone.rs:803–811,843–883,902–930`; `cond.rs:147–163,303–340,461–480` | `pthread_cond_timedwait.c:62–100`; musl sets its mask after releasing the mutex, velc before publishing the waiter |
| `Park`, `Error`, `Recognize`, `Resolve` | `standalone.rs:295–359,812–826`; `cond.rs:194–215` (the private park and what it recognizes), `483–525` | `pthread_cond_timedwait.c:100–117,136–139`; both suppress shared cancellation if the sequence changed |
| `Withdraw` | `cond.rs:263–291,384–435` | `pthread_cond_timedwait.c:117–135`; the waiter removes its own node or decrements the broadcaster's count |
| `StartBroadcast`, `Pick`, `DropGate`, `Ring`, `BroadcastReturn` | `standalone.rs:742–777`; `cond.rs:530–618,737–779` | `pthread_cond_timedwait.c:176–210`; musl opens only the first chosen barrier, and waiters hand over following barriers at relock, potentially requeueing to the mutex; velc opens all selected doors before returning |
| `SharedSeq`, shared `BroadcastReturn` | `standalone.rs:742–754` | `pthread_cond_broadcast.c:3–10` increments the sequence and wakes all |
| `BeginDestroy`, `DestroyWake`, `DestroyReturn`, `LastWake` | `standalone.rs:718–730,823–827` | `pthread_cond_destroy.c:3–13`, `pthread_cond_timedwait.c:109–110`; both mark shared destruction, advance the sequence, wake and drain waiters |
| `BroadcasterUnlock`, `Relock`, `Complete` | `standalone.rs:684–691,833–837,881–891,934–939`; the broadcaster's unlock and return/cleanup unlock are caller steps | `pthread_cond_timedwait.c:141–173`; musl suppresses ECANCELED after consuming a signal, whereas velc also prefers success to a timeout if the private signal took the node |

Controls: bypass the private wait for leaving nodes in `cond::notify`, or
return from shared destroy without waiting for the low waiter-count bits to
reach zero. TLC must reject them at `Lifetime` with private debt or a
nonzero shared count, respectively. The native replay on both libraries
broadcasts and destroys with the mutex held, then protects the condition
page before releasing the mutex. Both waiters return successfully without
using that page, and each unlocks an error-checking mutex, which refuses if the
wait came back without it. The `release` line is printed just before the
broadcaster unlocks. The control deliberately releases the mutex and waits for
both returns before destroying, a safe schedule that must fail the exact
trace comparison. Replay uses both futex modes in one process; it does not
exercise process aliases or force particular timeout/cancellation races.
