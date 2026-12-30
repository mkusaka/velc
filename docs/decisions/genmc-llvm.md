# Explore the extracted Rust concurrency code with GenMC

**Context.** Loom lacks the SeqCst total order. Check it and weak CAS under
RC11 and IMM without translating the locks to C by hand.
**Trial.** Use the upstream `genmc/genmc:v0.20.0` Linux amd64 image, pinned by
its SHA-256 manifest in `verification/genmc.py`. GenMC itself is Apache-2.0 or
MIT, with LLVM-derived files under the terms in upstream `LLVMLICENSE`. The
0.20.0 manual documents LLVM IR inputs, `-rc11`, `-imm`, loop unrolling and
spin liveness checks. The changelog introduced weak CAS and CAS failure order
support in 0.18.0, and reenabled IMM in 0.19.0. The driver tests these claims
with strong/weak CAS, Acquire/Relaxed failure and SeqCst/AcqRel controls.

**Compatibility evidence.** Run `52857559603` passed all 12 invocations
in 33 s including the image pull. It identified v0.20.0, `fab5bba`, built
with LLVM 19.1.7. Both models found spurious failure of matching weak CAS
but not strong CAS, stale data when a failed CAS is Relaxed but not Acquire,
and double-zero store buffering with release/acquire but not SeqCst.
These are compatibility probes, not an audit of every ordering pair.

**What runs.** The common extractor erases Verus and substitutes test kernel
calls. Rust emits LLVM IR with the shipped atomic order operands. The pinned
interpreter contains LLVM 19; the compiler is newer. Drop optimizer-only
capture attributes and new `memory(target_mem: ...)` summaries when
passing textual IR, not memory instructions or orders. Run `52857566586`
first built the Rust harness, then stopped at the memory attributes.
Runs `52857935699` and `52857943912` exposed the old whole-allocation
lifetime-marker signature and `icmp samesign` syntax. Restore the LLVM 19
size argument and drop the comparison hint, without removing lifetimes.
Use actual AArch64-target IR for IMM and x86-64-target IR for RC11.
Run `52859526767` then reached the interpreter: the direct IR needs
GenMC's `__VERIFIER_thread_*` entry points, not the `pthread.h` wrappers
available to its C compiler. RC11 run `52860469954` passed lock (14), FILE
lock (16), retirement (12) and futex (3) and their wrong versions. Other
cases hit an LLVM mixed-width initialization, an interpreter assertion, a
condition transformation timeout, or a blocked spin after reading a wake.
Use static initializers for the affected objects and annotate the modeled
sleep explicitly. The Arm Work job now downloads the IR by its producer's
artifact ID. None of the experimental tool is linked into object builds.

**Bound and limitations.** One participating main and one worker; up to
eight iterations of each surviving LLVM loop (three for the condition).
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
allocations. The model is not a check of Linux queue internals or progress.

**Decision.** Test this LLVM route before adding to required CI. Revisit if
instruction changes are needed, the models disagree on calibration, or the
bounded cases exceed the budget. Credit only scenarios with passing controls.
