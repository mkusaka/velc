# 0060: Sample longer schedules with Shuttle

**2026-12-31 · Adopted**

**Context.** Loom's weak-memory searches are small. Shuttle schedules the
same extracted Rust functions with four to eight threads without trying to
model weak memory. Preserve Loom's bounds and its negative controls.

**Trial.** Shuttle 0.9.12 is Apache-2.0. `verification/orders/Cargo.lock`
pins the crate (SHA-256 `2c211916f7d6abd67baf8068d8d0475e3ca47f7097fc5bddb7fe37ed17756052`)
and its dependencies. [`shuttle-std` 0.1.7's atomic module][sc] documents
that all atomic orderings are treated as SeqCst. The same extraction,
scenarios and user-space wait/wake queue are used where the backends agree.

[sc]: https://docs.rs/shuttle-std/0.1.7/src/shuttle_std/sync/atomic/mod.rs.html#11-14

**Scope.** `python3 verification/orders.py --shuttle --verus DIR --out DIR`
uses PCT with depth 5 and random scheduling, 100 executions per scheduler
and scenario at seed 314159, with a 40,000 scheduling-step limit. CI uses
four jobs. The lock and barrier loops use 32 rounds. The retirement case
is the existing two-thread scenario; the others use four, six or eight
threads. Deadlock and step-limit exhaustion are failures, not successful
searches. `--iterations` and `--seed` allow longer runs by hand.

The interrupt scenario delivers ECANCELED and ETIMEDOUT to distinct queued
waits before broadcast. It checks each error and compares the returning
thread's ID to the error-checking mutex's owner before unlock. A wrong
version skips relocking while preserving the wait result. Fork
copies a closed lock and payload into fresh storage, reopens both copies
and checks independent progress. It does not fork an OS process, execute
atfork handlers, or emulate address spaces beyond the distinct copy.

**Evidence.** Work run `52853741831` passed 46 Loom scenarios and all 40
negative invocations in 347 s with the existing bounds. Shuttle trial
`52853714364` ran 1,800 shipped schedules in 112 s including compilation.
All shipped runs and 16/18 controls passed. The random mutex and fork
controls exited 101 without the required deadlock report. Run `52856738781`
confirmed the random mutex reached the schedule limit, not a diagnosed
deadlock. The mutex test now verifies that releasing to queued peers
actually delivers a wake; the fork reports a missing child reopen before
trying to acquire it. Neither treats a schedule-limit failure as evidence.
Run `52857484876` passed all 1,800 good schedules and all 18 controls in
about 92 s including compilation, using the earlier merged base.

**Decision.** Keep the two runners separate: use Loom for ordering and
Shuttle for logic errors. The Shuttle version cannot establish publication,
atomic ordering, cancellation delivery by the OS, Linux futex semantics or
fairness. Revisit coverage if the default seeds miss the wrong versions or
the checks no longer fit the CI budget.
