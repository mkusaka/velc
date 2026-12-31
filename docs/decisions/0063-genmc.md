# 0063: Keep GenMC as a trial, not a repository check

**2026-12-31 · Rejected**

**Decision: not adopted.** GenMC adds useful LLVM-level weak-memory evidence,
but this trial did not qualify the lock, semaphore, condition and once suite
under both models. Keep Loom for bounded ordering checks (with its SeqCst
limit), herd7 for Arm instruction litmus, and Shuttle for larger sampled SC
schedules. Add neither an on-demand task nor a full-run job. No atomic site
gets a new evidence credit from this trial.

**What it added.** The compatibility run `52857559603` passed 12 invocations
in 33 s including image pull. Both RC11 and IMM exposed a spurious failure of
matching weak CAS but not strong CAS. Relaxed failure admitted stale payload
that Acquire failure forbade; release/acquire store buffering admitted two
zero reads that SeqCst forbade. This checks those LLVM/C probes, not every
success/failure order pair. No shipped defect was established.

**Results.** Counts are complete executions in the named bounded cases.

| Extracted case | x86-64 LLVM IR / RC11 | AArch64 LLVM IR / IMM |
|---|---|---|
| Internal lock | 14; weakened release caused a payload race. | 14 and the same control. |
| Semaphore | Original and ENOSYS fallback crashed in the checker; dropping a wake hit the post-return queue assertion. | Original and fallback also crashed; dropping a wake hit the same assertion. |
| Private condition | 864 normal; 46,024 each for timeout and cancellation; dropping a wake blocked. | 696 normal and the lost-wake control passed. Timeout and cancellation plans each hit the 100 s limit. |
| Once | 440; weakened release caused a payload race. | 1,173 and the same control after disabling inferred spins while retaining the explicit wait diagnostic. |

RC11 `52870290373` took 68 s including compilation and model startup. IMM
`52870295107` took 32 s to emit IR on Arm and 122 s in the x86-64 driver,
including the two concurrent timeouts. FILE lock, normal mutex, private
barrier, reader-writer lock, retirement and the isolated compare/enqueue
control also passed in both runs. No timeout or crash counts as a control.

**Method and limits.** The [trial source][trial] reused the `orders.py`
extraction, changing test spin counts, layout adapters and kernel calls, not
shipped atomic orders. Rust 1.100.1 emits newer IR than GenMC's LLVM 19.1.7:
the bridge translated lifetime-marker syntax and optimizer annotations. An
earlier interpreter reported a blocked once wait after reading a wake. The
condition needed pointer-width writes and stable test-only storage to get
past allocation errors under IMM; that route does not check its lifetimes.
The trial predates the lock changes in the integration base, so it is not a
verdict on that base's executing code.

The model used main and one worker and up to eight iterations per surviving
LLVM loop (four for the barrier). For F1–F6, one fenced bucket serialized
compare/enqueue and wake, with an identity RMW for the comparison; wake was
by name and count. The model separated private/shared keys and exercised
ENOSYS fallback, modeled errors and spurious success, and allowed one planned
restart. The bucket and synthetic RMW can add ordering. This is neither a
Linux futex model nor an unbounded safety or progress proof.

**Revisit** when the pinned interpreter runs both targets with passing
originals and intended diagnostics, without a fragile IR bridge or unexplained
crashes. GenMC v0.20.0 (`fab5bba`) is Apache-2.0 or MIT; LLVM-derived files use
the upstream `LLVMLICENSE`. The linux/amd64 image manifest was pinned to
`sha256:a01682f5a7ec385efc4415f536b0afcafc47523a987af036dae62169c04fa709`.

[trial]: https://github.com/mkusaka/velc/tree/fba7abd839b2a5da1e6aa2b143f5833ed9d87fa28849e231a0a989efd2d23c6c/verification/genmc
