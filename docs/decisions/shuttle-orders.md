# Sample longer schedules with Shuttle

**Context.** Loom's weak-memory searches are small. Shuttle schedules the
same extracted Rust functions with four to eight threads without trying to
model weak memory. Preserve Loom's bounds and its negative controls.

**Trial.** Shuttle 0.9.12 is Apache-2.0. `verification/orders/Cargo.lock`
pins the crate (SHA-256 `2c211916f7d6abd67baf8068d8d0475e3ca47f7097fc5bddb7fe37ed17756052`)
and its dependencies. The release's README and `shuttle-std` atomic docs
state that all atomic orderings are treated as SeqCst. The same extraction,
scenarios and user-space wait/wake queue are used where the backends agree.

**Scope.** `python3 verification/orders.py --shuttle --verus DIR --out DIR`
uses PCT with depth 5 and random scheduling, 100 executions per scheduler
and scenario at seed 314159, with a 40,000 scheduling-step limit. CI uses
four jobs. The lock and barrier loops use 32 rounds. The retirement case
is the existing two-thread scenario; the others use four, six or eight
threads. Deadlock and step-limit exhaustion are failures, not successful
searches. `--iterations` and `--seed` allow longer runs by hand.

The interrupt scenario delivers ECANCELED and ETIMEDOUT to distinct queued
waits before broadcast, then checks that both return with the mutex. Fork
copies a closed lock and payload into fresh storage, reopens both copies
and checks independent progress. It does not fork an OS process, execute
atfork handlers, or emulate address spaces beyond the distinct copy.

**Decision.** Keep the two runners separate: use Loom for ordering and
Shuttle for logic errors. The Shuttle version cannot establish publication,
atomic ordering, cancellation delivery by the OS, Linux futex semantics or
fairness. Revisit coverage if the default seeds miss the wrong versions or
the checks no longer fit the CI budget.
