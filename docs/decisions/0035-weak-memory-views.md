# 0035: Weak-memory views for the lock proofs

**2026-12-31 · Adopted**

## Context

The shipped locks need to pass a right to memory, not merely prove that
the lock word has one owner. The proof must not reorder C ABI operations,
replace the executable atomics, or use RC11's no-load-buffering rule.

## Tools considered

- The [pinned Verus](https://github.com/verus-lang/verus/tree/fb5279106582f89d3b3124a4650f55c31780443c)
  and the newer [rolling revision](https://github.com/verus-lang/verus/tree/7ade77e070e831c5eeea3ce601da23b229a44777)
  have sequentially consistent `vstd::atomic` and `atomic_ghost`. The latter
  couples one atomic step with ghost state but does not model memory orders.
  The rolling revision only adds a toolchain manifest relative to the pin.
- The pinned tokenized state machine guide and examples let clients exchange
  linear tokens at abstract transitions. That could replace parts of the share
  ledger, but it would not connect a relaxed, acquire or release instruction to
  its effect on a thread's view. Keep the existing transitions and futex proofs.
- MIT-licensed Verus has an experimental [`irc11` branch](https://github.com/verus-lang/verus/tree/d2b273e8d5831a607c144597d57e885f8050d34a)
  (see [#2716](https://github.com/verus-lang/verus/pull/2716), merged into
  `irc11`, not `main`). `ViewAt`, `ViewSeen` and `Objective` address the problem
  of keeping a bare memory right in a shared invariant. Enabling this mode
  replaces the SC atomic specifications and adopts an iRC11-based model;
  it is not an AArch64 justification for the existing multiword protocols.
- Asterinas's MPL-2.0 [weak-memory experiment](https://github.com/asterinas/vostd/pull/487)
  and [IRC11 RCU try-lock](https://github.com/asterinas/vostd/pull/1096) were
  also considered. The latter ties a protected resource to the *specific*
  unlocked write in the atomic history, even when the same bit pattern repeats.
  Its executable Boolean try-lock and experimental verifier mode do not replace
  a Linux futex lock with a fixed-width C word and erased arguments.

## Decision and evidence

Keep the pinned verifier. Build on the existing one-word modification-order
contracts and the view trial. Prove the ownership protocol against the identity
of the release write. Do not use a global order on relaxed operations to justify
access to plain memory. Reconsider upstream when a compatible released API
supports these atomics and its concurrency model covers the shipped targets.

The first check extends `verification/weak/litmus.py`: three threads, two
locations, seven operations. The test fixes the reads-from chain from lock
initialization to the first release, from there to the second owner's acquire,
and from the second release to the last acquire. Along that chain the reduced
C11, RC11 and Arm models allow the latest payload value. They forbid an older
value with release/acquire; weakening either order admits one. Relaxed payload
atomics keep the wrong versions defined. This does not prove C race freedom,
compiler lowering or arbitrary executions. It runs in the Arm memory suite.
[Arm run 52848532387](https://github.com/mkusaka/velc/actions/runs/52848532387)
checked commit `0cab331171d7754c44b8b5689a9f34e808e1b71b48e216682ca0fb2e4ba15adf`:
12.43 s for default litmus and 46.68 s for the trial with ten controls (four CPUs).

The signed lock now proves the handoff of a linear storage slot. The same
trusted RMW bodies supply the effects of the executed orders. An acquire after
release must name the write that deposited the slot. A first acquirer can read
initialization instead; the live-lock boundary supplies that slot. The waiter
mark and futex still use the existing history. The slot alone does not prove
the bytes behind `Locked` or `Guarded`.
