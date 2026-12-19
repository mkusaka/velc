# Private cancellation TCB prerequisites, not POSIX cancellation

On Linux x86-64 the new shared 12-byte atomic block keeps the prior TCB prefix
layout (pending at +60, mode/type at +64/+65, stack mapping at +72).
The existing CRT initializes fresh main and worker blocks explicitly
(enabled/deferred, not pending), before any publication. A fork child
keeps the copied cancellation fields of its one surviving thread but clears
the private signal lock: it cannot retain a vanished owner's lock in the
child's private mapping. The parent is unchanged. pthread_exit publishes
disabled/deferred before cleanup handlers or TSD destructors; pending is not
cleared. The public mode and explicit checkpoint do not implement public
requests, signal handlers, syscall cancellation or asynchronous delivery.

Verus checks actual fresh/teardown field values, not atomics, ordering, raw C
ownership or kernel behavior. Static layout and native object equality are
separate gates. The fixture injects entirely synthetic state into its own
thread, verifies actual native startup/clone/fork/exit/TSD behavior, and
checks that the public request and type APIs remain absent. It runs on static,
static PIE and owned PIE. It never sends cancellation signals or touches any
unrelated thread or process.

    bash tests/cancel-tcb/check.sh target/velc
    bash tests/cancel-tcb/proof-negative.sh

Future work before reporting cancellation: pin valid target lifetime across
request publication and private thread-directed signal delivery, reserved
signal handler/mask lifecycle and retry/exit, lossless syscall-point entry
and interrupted operations, explicit join-claim/semaphore rollback, condition
queue unlink plus mutex reacquisition before user cleanup, and genuine async
and cancellation-state transitions without corrupting active Rust frames.

## Hidden metadata transitions only

The hidden self-only mode helper accepts valid numeric states 0 (enabled),
1 (disabled) and 2 (masked), and the type helper accepts 0 (deferred) and
1 (asynchronous). On validation failure these internal routines return
EINVAL without writing the supplied old-value pointer or either mode
field. On success they publish the old value before storing only their
respective field. They do not clear the pending word, even for a masked
request. The hidden type routine's result 1 is a future caller's indication
that async was selected while an enabled pending request was observed;
the hidden query reports whether an explicit checkpoint would see an
enabled pending request. These indicators do not deliver cancellation.
An external caller cannot select another thread.

Verus covers the actual accepted-mode/old-field projections and explicit
or asynchronous pending decisions. Atomics, raw optional C output pointer
writes, compiler visibility and cross-thread ownership are separate trusted
or native-checked boundaries. The test injects pending state only into its
current thread and compares two actual local workers and the main thread.
The state setter is also exposed as pthread_setcancelstate. Changing state
does not by itself deliver anything.

    bash tests/cancel-tcb/modes-check.sh target/velc
    bash tests/cancel-tcb/modes-negative.sh

## Private cooperative checkpoint

The hidden native checkpoint can be called only by the current thread at an
explicitly safe point. With no request, or with cancellation disabled/masked,
it returns without consuming any pending state. With cancellation enabled and
a pending word, it invokes existing pthread_exit with the native opaque
all-ones cancellation result. This performs actual LIFO cleanup, TSD
destruction and join result publication. The private fixture posts a real request only to its own worker, checks
both no-op paths, observes actual
termination and an unrelated ordinary return, and verifies that a checkpoint
inside cleanup cannot restart exit now that metadata is disabled/deferred.
The existing three ABI-preserving initial/worker/fork/exit fixtures also run
without using public cancellation.

Verus checks the actual mode/pending dispatch and result word; threading,
cleanup callbacks, atomics, pointer lifetime and native exit are separate
trusted or tested boundaries. The hidden poster accepts no target, does not wake or signal anything,
retains old nonzero pending state, and changes 0 to 1 through a native CAS.
It returns 1 only for a newly published request, 0 for an existing one. It
does not deliver even when the caller is enabled and its type metadata is
async; only the separate explicit checkpoint can deliver. Thread atomics
and their hardware effects remain outside the numeric proof. Test workers
exercise the real posting API twice and retain the request through disabled
or masked checkpoints.

A general public cancellation request API, signals or program-counter
rewriting, and interruption of blocking calls are not implemented. The current
join/detach claim and signal lock are inside the target TCB allocation: one
cannot acquire them through a raw handle without first proving that allocation
is still alive. A general remote sender needs a liveness lease or equivalent
reclamation protocol acquired before touching that allocation. No weak remote
assumption is made here.

    bash tests/cancel-tcb/checkpoint-check.sh target/velc
    bash tests/cancel-tcb/checkpoint-negative.sh
