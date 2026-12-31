# 0125: Carry owner-word publications through RMWs

**2027-01-01 · Adopted**

A reader can acquire from another reader's acquire, and a writer can acquire
after several independent reader releases. Requiring every acquiring CAS to
read the releasing CAS directly would not describe the shipped protocol.
Record the head of the contiguous RMW suffix, as well as the immediate
predecessor. A release can publish at its own index; an acquire can observe a
publication only on its own word, at an index in its observed suffix. Only
a successful RMW can extend the suffix, produce a publication or import an
observation. Keep the direct receipt for opening the unique storage slot of
an exclusive lock; the sequence receipt is not permission to open that slot.

The shared crowd invariant for the reader-writer lock and `pthread_once`
starts at the initialized word, with no publication. Each successful unlock
records its publication; acquiring a share requires a receipt that covers
the latest one. Announcing a waiter and all futex transitions preserve that
publication. This says nothing about access to protected C byte storage, or
about an order spanning the independent waiter count. The live-object
boundary still binds C calls to the same initialized state.

The release-sequence cases in `verification/weak/litmus.py` and `herd.py`
check two words and three threads, with five operations for the intervening
RMW cases and six for the foreign-store variant. Weakening either endpoint
allows a stale payload. A foreign plain store can break the sequence in C11;
its stronger result in the Arm fragment is not a premise of the proof. The
proof controls weaken either endpoint, require the immediate predecessor
instead of a sequence, or forget to record the release. No new external body
is needed; the RMW contracts gain the suffix effect. The code-generation
passes do not execute any operation on these receipts. Keep weak CAS
monomorphic: the trial's signed type parameter lost its only inference site
after erasure, so neither native Kani runner could compile the value harness.

The wrong version of `contend` in `stream_lock.rs` that omits the waiter
mark was refused on AArch64 only after an attempt that ran out of the solver
limit. As in [0118](0118-mutant-margin-option.md), that function hides the
history now.
