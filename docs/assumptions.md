# Assumptions about threads, the kernel and memory

Proofs of code that several threads run say what Rust code does. They take for
granted what the kernel, the scheduler and the processor do. This is the list
of these assumptions, where each is used, and which test would notice if it
were wrong. A test shows that an assumption holds in many runs. It does not
prove it. General trust (Verus, Z3, the compilers, the machine ABI) is in
[verification/README.md](../verification/README.md).

The proofs, by the names used below:

| name | what | where |
|---|---|---|
| sem | the shipped semaphore, and the model of its progress | `crates/velc-sem/src`, `verification/liveness/sem.rs` |
| lock | the lock inside 13 units, the lock of a `FILE`, the gates of conditions and barriers | `crates/velc-lock/src`, `crates/velc-stdio/src/stream_lock.rs`, `verification/liveness/lock.rs` |
| crowd | reader-writer locks and `pthread_once` | `crates/velc-lock/src/crowd.rs`, `crowd_steps.rs`, `crates/velc-thread_sync_extra/src`, `crates/velc-sync/src`, `verification/liveness/crowd.rs` |
| mutex | normal, recursive and error-checking mutexes | `crates/velc-wait/src/normal.rs`, `mutex_state.rs`, `mutex_steps.rs`, `verification/liveness/mutex.rs` |
| orders | the search with loom for few threads | `verification/orders.py` |
| calls | the comparison of system calls with Kani | `verification/bounded/calls.rs` |

## What ties the code to the models

A model of `verification/liveness` speaks about runs made of `step`s. The proof
of the code has to show that the code makes no others.

| proof | each change of the shared state is a `step` | the steps of the kernel | a debt cannot be dropped |
|---|---|---|---|
| sem | forced: the invariant holds a history that only a `step` can extend, and `histories_are_beginnings` shows that these histories are the beginnings of the runs of the model | performed by verified code when the contract of the call says that the kernel acts | forced: a function has to return the same `Me` |
| lock, crowd, mutex | forced in the same way: `History` in `crates/velc-lock/src/history.rs`, and `the_code_is_modelled` in each model | performed by verified code (`parking` and `crowd_parking` in `futex.rs`, `park` and `unpark` in `normal.rs`) when the contract of the call says that the kernel acts | forced: a function has to return the share with the same `id` |

What "forced" does not cover for the locks:

- `reset` stores to the word without a proof. It makes a new lock in the child of
  a fork (C5). `held` and the first look at the owner of a `FILE` only load.
- The caller of `release`, `pthread_rwlock_unlock` or `pthread_mutex_unlock` does
  not show that it owns the lock (C3). A barrier
  shows it for its gate; the other users of the locks have no proof that spans
  from `acquire` to `release`.
- The rounds of a barrier: `register`, `depart` and `doze` have no contract, and
  `pthread_barrier_destroy` no proof. orders tries them.
- The calls of `pthread_rwlock_*` and `pthread_mutex_*` share the ghost state by the promise C1 only, so
  a proof does not see that an unlock gives back what a lock got.
- `pthread_once` calls a function of the caller. The proof has the thread that ran
  it and the thread that ends in it (`undo_once`, by its promise C6).
- `mutex_lock` and `mutex_unlock` in `standalone.rs` check the kind of a mutex and
  choose its code without a proof. The depth of a recursive mutex, robust and
  priority-inheriting mutexes have none either.
- That a loop ends. The progress of a waiting thread is a theorem about the model.

## Futex

| | assumption | used by | test |
|---|---|---|---|
| F1 | FUTEX_WAIT compares the word and puts the thread in the queue in one step, in the same order of events as the atomic operations on the word. One call does so at most once | sem, lock, crowd, mutex (`kernel_wait`), orders (`kernel::wait`, which may see an older value unless a wakeup came before) | `threads/futex.c` (another value does not sleep), `threads/semaphore.c`, `threads/signals.c` |
| F2 | FUTEX_WAKE for one thread wakes one if any sleeps; for `INT_MAX` it wakes all. Fewer than 2^31 threads sleep | sem, lock, crowd, mutex (`kernel_wake`), orders | `threads/futex.c` (one, all) |
| F3 | A wait that ends with an error, from a deadline, a signal or cancellation, did not use up a wakeup | sem, mutex (`kernel_wait`; for mutex also EINTR and EAGAIN may follow a wakeup). lock and crowd state the one of mutex and do not use it | `threads/futex.c` (wakeups lost), `threads/semrace.c` |
| F4 | A wait may return 0 without a wakeup. Nothing depends on the opposite | allowed by all of them | loom's `Notify` does so in orders |
| F5 | Private and shared operations do not see each other. If the kernel does not know private ones, they give ENOSYS and do nothing, and those without the flag work | sem (`reaches`, `has_private`) and lock, crowd and mutex (`Line.flag`, `understood`) state it. musl repeats a call without the flag, they do not: if the kernel does not know private ones nobody sleeps, which the invariant says, so no wakeup is lost; a lock and `pthread_once` then spin, and `pthread_mutex_lock` and the calls of a reader-writer lock return ENOSYS | `threads/futex.c` (private to shared); ENOSYS has no test, since no supported kernel gives it |
| F6 | FUTEX_WAKE uses the address only as a name. It may come after the memory was freed, and may then wake a stranger, who sees F4 | sem, lock, mutex, crowd | `threads/signals.c` (waiters free their condition), orders `cond2`, `cond3`, `barrier2`, `barrier3` |
| F7 | A wakeup by a thread that is still in `sem_post` or an unlock does not fail because its own process unmapped the shared page | sem, lock, mutex, crowd | none; the caller must not do so, as with musl |
| F8 | The id of a thread is positive and less than 2^30, as the futexes with an owner need it. Linux gives no more than 2^22 | mutex (`thread`) | none |

## Scheduling

These are used for progress only, never for the claims about counts and owners.

| | assumption | used by | test |
|---|---|---|---|
| P1 | A thread that owes a wakeup gets to make it (weak fairness of `wake_one`, `wake_all`, `wake`) | the four models | every thread test hangs if not |
| P2 | Some woken thread gets to look at the word again (weak fairness of `look`, `claim`, `take`). This includes that the loop of a weak exchange ends: it may fail for no reason or because others are faster, but not for ever | sem, lock, mutex | the same |
| P3 | An owner releases the lock at some time | lock, mutex | none; it is a condition on the caller |
| P4 | Nothing is assumed about which thread runs or gets the token. No proof promises one to a particular thread, and a writer may wait for ever | all | none |

That the shipped code reaches the moments of P1 and P2 without waiting for
anything else is read from the source. Verus does not prove that these
functions end; `ENDLESS` in `verification/boundary.py` names them.

## Signals and cancellation

| | assumption | used by | test |
|---|---|---|---|
| S1 | A signal handler that returns leaves the thread where it was. A handler may post; the proof treats it as one more thread | sem, lock, mutex, crowd | `tests/thread/sem.c` (a handler posts), `threads/semrace.c` |
| S2 | A handler does not leave a wait with `longjmp`, and a thread in a wait does not end by asynchronous cancellation. Then its debts would be lost, as with musl | sem, lock, mutex, crowd | none; it is a condition on the caller |
| S3 | While cancellation is masked, a request during the wait gives ECANCELED, once, and only if the call had not returned yet | sem (`hold_cancellation`, `kernel_wait`), conditions; `crates/velc-cancel` proves the decisions, not the assembly | `threads/semrace.c`, `threads/cancel.c`; `tests/cancel-wait-entry` on x86-64 only |
| S4 | `pthread_testcancel` ends the thread or does nothing | sem proves that the thread owes nothing at both places (`allow_cancellation`, `cancellation_point`) | `threads/cancel.c` |
| S5 | The kernel gives any answer to a system call, except that the harness ends the wait after four calls | calls | none; it assumes less than the kernel does |

## Memory

| | assumption | used by | test |
|---|---|---|---|
| M1 | Operations with `SeqCst` on one semaphore behave as if they happened one after the other (vstd's atomics). The shipped semaphore has no weaker one, and the futex calls take part in that order | sem | `threads/semaphore.c`; loom does not run the semaphore |
| M2 | A read-modify-write that succeeds acts on the latest value of its word, whatever its order. Loads and failed exchanges say nothing | lock, crowd, mutex (`word.rs`) | orders |
| M7 | An Acquire load that finds a value which only releases write comes after that write. So "done" in the control of `pthread_once` is evidence that somebody has done it | crowd (`recalled` in `word.rs`) | orders `once2`, `once3`, and a wrong version with a Relaxed load |
| M3 | An owner sees what the last owner wrote (Acquire and Release) | not claimed by any Verus proof | orders, with wrong versions for each unit |
| M4 | The read of the count by the owner of a mutex is recent enough; argued by hand in `mutex_steps.rs` | mutex (`read_count`) | orders `mutex2`, `mutex3` |
| M5 | Loom explores the C11 model with `SeqCst` taken as `AcqRel`, for two or three threads, mostly with a bound on preemptions | orders | does not apply |
| M6 | The count of waiters of a mutex does not overflow: there are fewer than 2^32 threads. The semaphore needs nothing like it, its count is proved modulo 2^32 | mutex (`add_one`) | none |

An atomic operation keeps the order of the source. No order was changed to make
a proof possible.

## The C caller

| | assumption | used by | test |
|---|---|---|---|
| C1 | The object is live, was made by its init function or initializer, and only these functions change it. All calls on it share one ghost state | `live` in sem and mutex, `live_signed`, `live_unsigned`, `live_spin`, `live_barrier` in lock, `live` of `velc-sync` and `live_once` in crowd. They also say which flag all calls use | none; otherwise the behaviour is undefined |
| C2 | Nobody uses or sleeps on memory that is given to `sem_init` | sem (`fresh`, `place`) | none |
| C3 | Only an owner unlocks | `owned_by_caller`, `part_of_caller` in lock, crowd and mutex | none |
| C4 | A deadline is readable and does not change during the call; the output of `sem_getvalue` is writable | sem (`malformed`, `kernel_wait`, `store`) | none |
| C5 | In the child of a fork no thread sleeps on a lock or has it, so `reset` makes it a new one. The kernel gives the child memory with lines of its own | lock (`reset` of `Lock` and of the lock of a `FILE`) | `tests/aarch64/gaps/forks.c` |
| C6 | The cleanup handler of `pthread_once` runs only in the thread that was chosen, once, and only if the function did not return | crowd (`whole_of_caller`, `call`) | `tests/thread/once.c`, orders `once2`, `once3` |

Tests named `threads/` are in `tests/aarch64/threads`. `run.py` there runs them
with musl and with velc and compares the output.
