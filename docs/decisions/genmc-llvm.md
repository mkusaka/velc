# Explore the extracted Rust concurrency code with GenMC

**Context.** Loom does not implement the SeqCst total order. A second checker
should distinguish that case, test weak compare-exchange, and search both RC11
and IMM without translating the locks to C by hand.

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
passing textual IR, not memory instructions or orders. Run `52857049516`
found missing semaphore extraction imports. Run `52857566586` built the
Rust harness but was stopped by the unsupported memory attribute syntax.
Runs `52857935699` and `52857943912` exposed the old whole-allocation
lifetime-marker signature and `icmp samesign` syntax. Restore the LLVM 19
size argument and drop the comparison hint, without removing lifetimes.
Use actual AArch64-target IR for IMM and x86-64-target IR for RC11.
Run `52859526767` then reached the interpreter: the direct IR needs
GenMC's `__VERIFIER_thread_*` entry points, not the `pthread.h` wrappers
available to its C compiler. The condition also exceeded the transform
budget. The experimental tool is not linked into object builds.

**Bound and limitations.** One participating main and one worker; up to
eight iterations of each surviving LLVM loop (four for the condition, with
GenMC's inliner and loop-jump threading disabled). A result needs nonzero completed
executions; truncation is not proof of liveness. For waits, the model locks
one bucket for compare/enqueue and wake, uses a fence and an identity RMW to
read the latest word, and makes wake an address-only operation. This is not
an exact model of Linux: the identity RMW and bucket can add ordering.
Separate keys, ENOSYS, timeout/error removal, spurious success, one restart,
and wake-one/all are modelled. The extended sweep enumerates additional
finite disturbance plans. No arbitrary signal sequence or kernel progress
claim follows.

**Decision.** Test this LLVM route before adding to required CI. Revisit if
the input LLVM syntax needs instruction changes, RC11/IMM disagree on a
compatibility control, or the bounded cases exceed the time budget. Do not
credit a scenario whose control or tool startup did not pass.
