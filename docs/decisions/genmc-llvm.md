# Explore the extracted Rust concurrency code with GenMC

**Context.** Loom lacks the SeqCst total order. Check it and weak CAS under
RC11 and IMM without translating the locks to C by hand.

**Trial.** Use the upstream `genmc/genmc:v0.20.0` Linux amd64 image, pinned by
its SHA-256 manifest in `verification/genmc.py`. GenMC itself is Apache-2.0 or
MIT, with LLVM-derived files under the terms in upstream `LLVMLICENSE`. The
0.20.0 manual documents LLVM IR inputs, `-rc11`, `-imm`, loop unrolling and
spin liveness checks. The changelog introduced weak CAS and CAS failure order
support in 0.18.0, and reenabled IMM in 0.19.0.

**Compatibility evidence.** Run `52857559603` passed all 12 invocations
in 33 s including the image pull. It identified v0.20.0, `fab5bba`, built
with LLVM 19.1.7. Both models found spurious failure of matching weak CAS
but not strong CAS, stale data when a failed CAS is Relaxed but not Acquire,
and double-zero store buffering with release/acquire but not SeqCst.
These probes do not audit every ordering pair.
**What runs.** The common extractor erases Verus and substitutes test kernel
calls. Rust emits LLVM IR with the shipped atomic order operands. The pinned
interpreter contains LLVM 19; the compiler is newer. Drop optimizer-only
capture attributes and new `memory(target_mem: ...)` summaries when
passing textual IR, not memory instructions or orders. Runs `52857566586`,
`52857935699` and `52857943912` exposed new attributes, lifetime markers and
`icmp samesign`; restore LLVM 19's size argument and drop optimizer hints.
Run `52859526767` found direct IR needs GenMC's `__VERIFIER_thread_*` hooks.
Use AArch64-target IR for IMM, downloaded by producer artifact ID, and
x86-64-target IR for RC11. No tool code enters the shipped builds.

**Shipped extraction trials.** RC11 `52864234289` passed lock (14), FILE
(16), mutex (25), barrier (1232), once (440), rwlock (20), retirement (12)
and futex (3), with negatives. AArch64 IMM `52864769961` passed lock (102),
FILE (95), once (7738), and retirement (12), with negatives. Condition's
aggregate copies caused mixed-width errors; semaphore crashed at the loop
cutoff. IMM returned the queued value from the wait hook and timed out on
the barrier. The next trial writes queue links at pointer width, uses one
semaphore spin before parking, and waits again on a queued word.

**Bound and limitations.** One participating main and one worker; up to
eight iterations of each surviving LLVM loop (four for the default barrier).
A result needs nonzero complete executions. Truncation is not a liveness
proof. The futex abstraction covers these alternatives within the bounds:

- F1: one bucket serializes compare/enqueue and wake. A fence and an identity
  RMW model the ordered word observation. One restart can leave and recompare.
- F2: wake consumes at most the requested count; `INT_MAX` covers all slots.
- F3: timeout, cancellation or signal may remove a queued wait before a wake.
  Normal mutex wait also permits selected EINTR/EAGAIN after a wake.
- F4: one disturbance can return success without a wake.
- F5: keys separate private/shared and a plan can reject private ops with
  ENOSYS (including the semaphore fallback).
- F6: wake compares integer names without touching memory at those names.

The identity RMW and bucket can add ordering. The extended sweep enumerates
finite disturbance plans, not arbitrary signal histories or recycled address
allocations. The model does not check Linux queue internals or progress.

**Decision.** Test this LLVM route before adding to required CI. Revisit if
instruction changes are needed, the models disagree on calibration, or the
bounded cases exceed the budget. Credit only scenarios with passing controls.
