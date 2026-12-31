# 0104: Check the two emitted timer context handoffs at their Rust cutpoints

**2026-12-31 · Adopted**

**Decision.** Check the final sequences of the timer owner and cleanup
functions, where `callback::begin` is inlined. Bind both calls to the same
`serve` function and pin the bytes of both sequences after resolving the
call targets. Compose the save and reload over an SMT memory array, with
the owner frame and liveness of its timer as premises. Do not claim a
check of the Rust code that establishes the cutpoints or renews the thread.

**Trial.** The native interpreter disassemblies show a direct call on both
paths and CPUs, not a return to the old cleanup context. A local LLVM
relocatable, archive and DSO fixture reproduced the two sequences per
CPU. The correct save/reload and bad-address/pivot controls took under
0.2 s per CPU including exploratory Z3 5.5.0. No new solver is needed.

**Limits.** Musl 1.2.6 uses setjmp and longjmp here; reconstructing a fresh
`serve` call is not a port of those instructions. The model omits callback
semantics, Rust prologues, signal delivery, cancellation renewal and
unwinding. Revisit if the owner layout or emitted call sequence changes.
