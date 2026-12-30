# Assumptions about threads, the kernel, memory and ELF files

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
| lock | the lock inside 14 units, the lock of a `FILE`, the gate of a barrier | `crates/velc-lock/src`, `crates/velc-stdio/src/stream_lock.rs`, `verification/liveness/lock.rs` |
| crowd | reader-writer locks and `pthread_once` | `crates/velc-lock/src/crowd.rs`, `crowd_steps.rs`, `crates/velc-thread_sync_extra/src`, `crates/velc-sync/src`, `verification/liveness/crowd.rs` |
| mutex | normal, recursive and error-checking mutexes | `crates/velc-wait/src/normal.rs`, `mutex_state.rs`, `mutex_steps.rs`, `verification/liveness/mutex.rs` |
| cond | private conditions: their gate, the list of waiters, and the two kinds of words at which a thread waits for another one (a waiter for its signal, a signal for waiters that leave). Each of these words is a `Door` | `gate.rs`, `gate_state.rs`, `cond.rs`, `cond_state.rs`, `cond_steps.rs` and `queue.rs` in `crates/velc-wait/src`, `verification/liveness/door.rs`; for the gate the model of lock |
| stream | the buffer of a `FILE` and the memory behind fmemopen, open_memstream and open_wmemstream | `crates/velc-stdio/src/buffer.rs`, `memstream.rs` |
| alloc | malloc and its relatives, and the memory behind them | `crates/velc-alloc/src` |
| orders | the search with loom for few threads | `verification/orders.py` |
| regex | the compiled expression behind a `regex_t`, the subject, and the arrays that a call fills | `crates/velc-regex/src/object.rs`, `chars.rs`, `room.rs` |
| calls | the comparison of system calls with Kani | `verification/bounded/calls.rs` |

## What ties the code to the models

A model of `verification/liveness` speaks about runs made of `step`s. The proof
of the code has to show that the code makes no others.

| proof | each change of the shared state is a `step` | the steps of the kernel | a debt cannot be dropped |
|---|---|---|---|
| sem | forced: the invariant holds a history that only a `step` can extend, and `histories_are_beginnings` shows that these histories are the beginnings of the runs of the model | performed by verified code when the contract of the call says that the kernel acts | forced: a function has to return the same `Me` |
| lock, crowd, mutex | forced in the same way: `History` in `crates/velc-lock/src/history.rs`, and `the_code_is_modelled` in each model | performed by verified code (`parking` and `crowd_parking` in `futex.rs`, `park` and `unpark` in `normal.rs`) when the contract of the call says that the kernel acts | forced: a function has to return the share with the same `id` |
| cond | forced for the gate and the doors. The word that decides between a signal and a waiter that gives up has an invariant, but no history | performed by verified code (`dozing` in `futex.rs`) when the contract of the call says that the kernel acts | a thread has to return the share, but `signal` and `private_cond_wait` make the memory on their stacks from a promise |

What "forced" does not cover for the locks:

- `reset` stores to the word without a proof. It makes a new lock in the child of
  a fork (C5). `held` and the first look at the owner of a `FILE` only load.
- The C caller of `pthread_rwlock_unlock`, `pthread_mutex_unlock`, `pthread_spin_unlock`
  or `funlockfile` does not show that it owns the lock (C3). The code of this library
  does: `release` takes the `Key` that `acquire` gave, and a wait on a condition gives
  the mutex back that it was called with. Only a fork keeps a lock from one call to
  the next (`close` and `reopen`).
- The rounds of a barrier: that no count goes below zero, that a round begins when all
  have left the last one, and that nobody leaves before it is full are proved
  (`rounds.rs`). That each sleep of a barrier ends (`doze`, `rouse`) and
  `pthread_barrier_destroy` have no proof. orders tries them.
- The calls of `pthread_rwlock_*` and `pthread_mutex_*` share the ghost state by the promise C1 only, so
  a proof does not see that an unlock gives back what a lock got.
- `pthread_once` calls a function of the caller. The proof has the thread that ran
  it and the thread that ends in it (`undo_once`, by its promise C6).
- `mutex_lock` in `standalone.rs` checks the kind of a mutex and chooses its code
  without a proof; `mutex_unlock` has one. The depth of a recursive mutex, robust and
  priority-inheriting mutexes have none.
- `signal` and `private_cond_wait` in `standalone.rs` prepare the stack and choose the
  result without a proof, and `__pthread_cond_timedwait` masks cancellation without one.
  `mutex_lock` at the end of a wait is a call whose contract says nothing.
- That the waiters which a signal chose were the first is not stated as one theorem. The
  code takes them from the front of a list whose order is proved, and `choose_waiters`
  shows that it stops early only if the list is empty.
- Conditions that processes share: only their decisions are proved. That no signal
  is lost there is false in general, as with musl: the sequence number wraps after
  2^32 signals, and FUTEX_WAKE may choose a thread that began to wait later. That
  `pthread_cond_destroy` waits for the last waiter is tested, not proved.
- That a loop ends. The progress of a waiting thread is a theorem about the model.

## Futex

| | assumption | used by | test |
|---|---|---|---|
| F1 | FUTEX_WAIT compares the word and puts the thread in the queue in one step, in the same order of events as the atomic operations on the word, and FUTEX_WAKE looks for sleepers in that order. Linux has a full barrier before each of these loads. An exchange without a release may still be on its way then, so the proofs may ask to sleep only for a value that is not 0 (M8). The same call may leave the queue for a signal, compare again and sleep again, any number of times: the kernel does so if the handler has SA_RESTART, or if there is none. A wakeup in between finds nobody. The proofs allow it (`enters` and `leaves` in `futex.rs`), so no wakeup is lost by it | sem, lock, crowd, mutex, cond (`kernel_wait`), orders (`kernel::wait`, which may see an older value unless a wakeup came before) | `threads/futex.c` (another value does not sleep; the same call after a handler), the tests `again_...` of orders, `threads/semaphore.c`, `threads/signals.c` |
| F2 | FUTEX_WAKE for one thread wakes one if any sleeps; for `INT_MAX` it wakes all. Fewer than 2^31 threads sleep | sem, lock, crowd, mutex, cond (`kernel_wake`), orders | `threads/futex.c` (one, all) |
| F3 | A wait that ends with an error, from a deadline, a signal or cancellation, did not use up a wakeup | sem, mutex (`kernel_wait`; for mutex also EINTR and EAGAIN may follow a wakeup). lock and crowd state the one of mutex and do not use it; cond does for a waiter that gives up | `threads/futex.c` (wakeups lost), `threads/semrace.c` |
| F4 | A wait may return 0 without a wakeup. Nothing depends on the opposite | allowed by all of them | loom's `Notify` does so in orders |
| F5 | Private and shared operations do not see each other. If the kernel does not know private ones, they give ENOSYS and do nothing, and those without the flag work | sem (`reaches`, `has_private`) and lock, crowd and mutex (`Line.flag`, `understood`) state it. musl repeats a call without the flag, they do not: if the kernel does not know private ones nobody sleeps, which the invariant says, so no wakeup is lost; a lock and `pthread_once` then spin, and `pthread_mutex_lock` and the calls of a reader-writer lock return ENOSYS | `threads/futex.c` (private to shared); ENOSYS has no test, since no supported kernel gives it |
| F6 | FUTEX_WAKE uses the address only as a name. It may come after the memory was freed, and may then wake a stranger, who sees F4 | sem, lock, mutex, crowd, cond (`wake`, and `unpark` of the gate) | `threads/signals.c` (waiters free their condition), orders `cond2`, `cond3`, `barrier2`, `barrier3` |
| F7 | A wakeup by a thread that is still in `sem_post` or an unlock does not fail because its own process unmapped the shared page | sem, lock, mutex, crowd | The proofs assume it. It can fail, because another thread may get the object, give it back and unmap it. Nobody is forgotten then: that thread sees the number of waiting threads and wakes them itself. `gone3` in `verification/orders.py` tries it for the reader-writer lock. Shared barriers and robust mutexes use `velc-lock/src/vm.rs` instead: it is proved that `munmap` and the like go on only after nobody was counted there, and that a thread leaves the count once for each time that it came (`unmap2`, `gaps/locks.c`). That a barrier enters the count before its last use is proved; for robust mutexes it is read from the source |
| F8 | The id of a thread is positive and less than 2^30, as the futexes with an owner need it. Linux gives no more than 2^22 | mutex (`thread`) | none |

## Scheduling

These are used for progress only, never for the claims about counts and owners.

| | assumption | used by | test |
|---|---|---|---|
| P1 | A thread that owes a wakeup gets to make it (weak fairness of `wake_one`, `wake_all`, `wake`) | all models | every thread test hangs if not |
| P2 | Some woken thread gets to look at the word again (weak fairness of `look`, `claim`, `take`). This includes that the loop of a weak exchange ends: it may fail for no reason or because others are faster, but not for ever | sem, lock, mutex | the same |
| P3 | An owner releases the lock at some time | lock, mutex | none; it is a condition on the caller |
| P5 | A thread that has a part of a door gives it back at some time (weak fairness of `part`) | the model `door`. In the code these threads first have to get the gate, or have it | `threads/signals.c` |
| P4 | Nothing is assumed about which thread runs or gets the token. No proof promises one to a particular thread, and a writer may wait for ever | all | none |

That the shipped code reaches the moments of P1 and P2 without waiting for
anything else is read from the source. Verus does not prove that these
functions end; `ENDLESS` in `verification/boundary.py` names them.

## Signals and cancellation

| | assumption | used by | test |
|---|---|---|---|
| S1 | A signal handler that returns leaves the thread where it was. A handler may post; the proof treats it as one more thread | sem, lock, mutex, crowd, cond | `tests/thread/sem.c` (a handler posts), `threads/semrace.c` |
| S2 | A handler does not leave a wait with `longjmp`, and a thread in a wait does not end by asynchronous cancellation. Then its debts would be lost, as with musl | sem, lock, mutex, crowd, cond | none; it is a condition on the caller |
| S3 | While cancellation is masked, a request during the wait gives ECANCELED, once, and only if the call had not returned yet | sem (`cancel_state`, `kernel_wait`), conditions; `crates/velc-thread/src/cancel.rs` proves the decisions, not the assembly | `threads/semrace.c`, `threads/cancel.c`; `tests/cancel-wait-entry` on x86-64 only |
| S4 | `pthread_testcancel` ends the thread or does nothing. A thread that comes from C owes no semaphore anything (`caller`, once in a call; `static.py` looks for the places) | sem proves that this call owes its semaphore nothing at both places (`cancellation_point`): the state that it shows is the one that `begin` made of the `Call` of this call, and not a new one. It says nothing about what the thread holds of other units | `threads/cancel.c` |
| S5 | The kernel gives any answer to a system call, except that the harness ends the wait after four calls | calls | none; it assumes less than the kernel does |

## Memory

| | assumption | used by | test |
|---|---|---|---|
| M1 | Operations with `SeqCst` on one semaphore behave as if they happened one after the other (vstd's atomics). The shipped semaphore has no weaker one, and the futex calls take part in that order | sem | `threads/semaphore.c`; loom does not run the semaphore |
| M2 | A read-modify-write that succeeds acts on the latest value of its word, whatever its order. Loads and failed exchanges say nothing. A plain store comes after every write that its thread has seen, so the proof asks that this is the last one: the owner of a spin lock saw its own write, and the owner of the gate of a barrier those of the last owner and round. The store that opens the door of a waiter is the first one to its word | lock, crowd, mutex, cond (`word.rs`, `seen.rs`; also `store_at` and `subtract_at`) | orders |
| M7 | An Acquire load comes after the write whose value it finds, if that write releases. `recalled` in `word.rs` gives evidence for a value only while no write without a release put it into this word: each operation notes in `relaxed` of the word which values such a write left there. That "done" of `pthread_once` and the open door of a waiter are never written so is proved in their invariants | crowd, and cond for an open door | orders `once2`, `once3`, and wrong versions: a Relaxed load, "done" written without a release, evidence from a value that a relaxed exchange wrote |
| M3 | An owner sees what the last owner wrote (Acquire and Release) | cond: the list goes from owner to owner of the gate, and the memory of a waiter through its words. The proof asks for Acquire and Release at the gate, for Release where the door of a waiter opens and for both at a count; at the word that says who a waiter belongs to it takes the orders of the source as enough. At the gate of a barrier it follows from M4: the word of the gate passes on what its last owner had seen of the other words (`Marks` in `rounds.rs`). No other Verus proof claims it | orders, with wrong versions for each unit. Loom sees the atomic words, but not the links in the memory of a waiter, so it does not notice a Relaxed store to `ready`; Verus does |
| M4 | All writes to one word are in one order. A thread never reads an older value than one that it wrote or read before, or that a thread had seen whose release it read with an acquire, also through read-modify-writes in between. A load says no more: it may be old | mutex (`seen.rs`: what the owner reads in the count of waiters is not older than the thread that left the mark, so the argument that no wakeup is lost is a proof now), the words of a barrier. Both use `velc-lock/src/seen.rs`. What a thread has seen (`Eyes`) stays with it: the type is not `Send`, no invariant that threads share has it, and each unit checks that for its invariants (`everywhere`, `bare`). It goes to another thread only by a release and an acquire of one word (`carries`) | orders `mutex2`, `mutex3`, `barrier2`, `barrier3`, with wrong versions for the orders at both |
| M8 | The operations on all words that a proof ties together, and the steps of the kernel on them, can be put in one order, if each write of a thread releases, or is an exchange with an acquire that finds a 0 while no other word is `adrift`: loaded by the thread without an acquire, and no write with a release since (`ready` in `seen.rs`). C11 does not promise this; it comes from AArch64 and x86-64, and from compilers that move nothing over an acquire or a release. On AArch64 it rests on LDAXR, LDAR, CASA or SWPA for an acquire, not LDAPR, and on a compiler that does not move an acquire above an earlier release of the same thread, which C11 would let it do. That each thread keeps the condition within a call is proved where `Eyes` are used. An exchange that fails is a load without an acquire and says nothing about the other threads | mutex, barrier, `vm.rs`, condition: it is a requires clause of each write that need not release. The store and the count that end the use of a waiter's memory ask for their orders instead (`store_at`, `subtract_at`). `Eyes` come once in a call, from `comer`. That nothing is adrift at its begin is a promise of the entry; that each call ends so is proved for the functions that take them. A handler of a signal that makes a call in the middle of another one is not covered. [weak-memory.md](weak-memory.md) counts the places | `verification/weak/litmus.py` tries small programs in the models of C11, RC11 and AArch64, with the kernel; [weak-memory.md](weak-memory.md) says what it leaves out; `verification/writes.py` reads the source for the usual ways to write to such a word without a contract, and says which it does not see; `verification/acquires.py` finds a weaker acquire in the built library; wrong versions of the mutex, the barrier and the condition |
| M9 | Where `Alone` is claimed the calling thread is the only one of the process until the value ends: the start of the process up to the first code of the program, in the interpreter from its first call to its last. What was written then is seen by every later thread, since it was made afterwards | `claim`, `set`, `get` in `alone.rs` of base, for the values that `rt` keeps from the start and the functions that the interpreter registers in `dl` | read from the source; rustc refuses a second use, with a wrong version |
| M10 | Who has the lock of a `Locked` is the only one to use its state, and finds it as the last owner left it. This is A3 for the other units: that the last owner left it `good` is proved where the user is verified, and M3 is only searched | `open` in `locked.rs`, for random, mntent and tsd | orders `lock2`, `lock3` |
| M5 | Loom explores the C11 model with `SeqCst` taken as `AcqRel`, for two or three threads, mostly with a bound on preemptions | orders | does not apply |
| M6 | A process has fewer than 2^30 threads, and a thread is in one call on a mutex or a condition at a time (`Present`). A handler of a signal that waits in the middle of such a call counts as one more thread. So the count of waiters of a mutex, and the one of waiters that leave a condition, do not overflow: that is proved from it. The same holds for the two counts of `vm.rs`. The semaphore needs nothing like it, its count is proved modulo 2^32 | mutex, cond, vm (`threads` in `seen.rs`). The C entries make a `Present` with `comer`, once in each call. A thread has two of them: one for the object, and one for `vm.rs`, as a waiter of a condition can give back a shared robust mutex while the list has the first | none |

An atomic operation keeps the order of the source. No order was changed to make
a proof possible.

## The C caller

| | assumption | used by | test |
|---|---|---|---|
| C1 | The object is live, was made by its init function or initializer, and only these functions change it. All calls on it share one ghost state | `live` in sem and mutex, `live_signed`, `live_marked`, `live_spin`, `live_barrier` in lock, `live` of `velc-sync` and `live_once` in crowd, `live` of `gate.rs` in cond, which takes the condition itself and uses up a `Promise` of the C entry. They also say which flag all calls use | none; otherwise the behaviour is undefined |
| C2 | Nobody uses or sleeps on memory that is given to `sem_init` | sem (`fresh`, `place`) | none |
| C3 | Only an owner unlocks, once for each lock. The C entry makes the right of the owner from this promise and gives it to a verified function that asks for it. Verified code cannot call an entry, so it never gets a second owner | the entries `__pthread_mutex_unlock`, `__pthread_cond_timedwait`, `__pthread_rwlock_unlock`, `pthread_spin_unlock`, and `Lock::release` for manual ownership of a `FILE` | none |
| C9 | What closes a lock for a fork opens it once afterwards, in the parent and in the child | lock (`reopen`) | `tests/aarch64/gaps/forks.c` |
| C4 | A deadline is readable and does not change during the call; the output of `sem_getvalue` is writable | sem (`deadline`, `kernel_wait`, `store`), crowd (`deadline_of`, `kernel_wait`) | none |
| C5 | In the child of a fork no thread sleeps on a lock or has it, so `reset` makes it a new one. The same is true of the two words of `vm.rs`, which the child sets to 0. The kernel gives the child memory with lines of its own | lock (`reset` of `Lock` and of the lock of a `FILE`), vm (`words`) | `tests/aarch64/gaps/forks.c` |
| C10 | Only `vm.rs` uses its two words, which are private there; a fork clears them (C5). They are 0 at the start | vm (`words`) | read from the source |
| C11 | Linux has the queue of robust mutexes and of those that inherit priorities, so the calls for it and the list of a thread are trusted. A thread that finds its number in the word of a mutex is its owner, and stays it until it gives the mutex back; only the owner changes the count of its locks. `Look` in `owner.rs` is the evidence of that load: it stays on its thread, and a call from C has one at a time. Proved of the unlock are the choice between the three; that what gives the mutex back has the evidence that this thread owns it, for this mutex and with its last lock; that the thread first takes it out of the list, then gives it back, once, and wakes after that; that no step is left out: a call that owns the mutex ends only after it counted one lock less, or gave the mutex back, cleared the pending entry and made the wake that it owes (`done`; the wake of a mutex that inherits priorities is part of the call to Linux); the word that it leaves for the one that it read; and when, where and how many threads the wake asks for. Not proved are the number that the call returns, that the cleared entry is that of this thread, what the calls do to the list, and the end of a thread that still has mutexes (`give_up_all`), which has no proof. A wake-up can be lost if a process is killed after the pending entry is cleared and before the wake, or if the thread that was woken is killed before it takes the mutex: others then sleep on until the next unlock. musl 1.2.6 clears the entry before the wake too, in `pthread_mutex_unlock` and at the end of a thread | mutex (`look`, `me`, `depth` in `owner.rs`, `own_list`, `announce`, `address`, `call` in `robust.rs`, `hand_over` there and in `pi.rs`, `forget` in `normal.rs`) | `gaps/locks.c`, `owner_looks`, `robust_steps`, `special_unlocks` |
| C6 | The cleanup handler of `pthread_once` runs only in the thread that called the function, once, and only if the function did not return. That this thread was chosen is proved: `call` asks for its share | crowd (`undo_once`, `call`) | `tests/thread/once.c`, orders `once2`, `once3` |
| C7 | A condition may end when all its waiters were signaled, and not before. So a thread may use it from its call until then (`Right`): a signal until it returns, a waiter until it is signaled. The proof takes the right of a waiter away when the mutex is unlocked, and only a waiter that gave up before a signal came has another one | cond (`live`, `let_go`) | `threads/signals.c` (a condition whose page goes away after the broadcast), orders `quit2`, `quit3` |
| C8 | The memory on the stack of `signal` and `private_cond_wait` has the values that the lines above gave it, and nobody else uses it before the call. The deadline and its clock (`Until`) stay there during the call | cond (three `assume_new` for `notify` and one for `wait_in_list` in `standalone.rs`, `kernel_wait`). That the calls give all of it back is proved | read from the source |

## The buffer of a stream

`Buffer` takes nothing for granted about the order of the calls. What it cannot
see is who else uses the memory.

| | assumption | used by | test |
|---|---|---|---|
| B1 | Memory for a buffer, also that of `setvbuf`, is one live object that only the stream uses, with room for the eight bytes in front that `buffer_plan` keeps. It stays until `setvbuf` gives another one and the window in use has left it, or until the stream is closed. It may be given twice | stream (`lend` in `Buffer::new` and `Buffer::replace`) | `stdio/ops.c` (`setbuf`, `setbuffer` and `setvbuf` at any time, often with the same array) |
| B2 | What a C caller wants to write is readable, has a value, and is not in the buffer; where it wants to read to is writable and nobody else uses it meanwhile | stream (`given`, `wanted`; `read_wide_line`, `write_wide` and `encode_piece` for wide lines and strings, which end with a zero) | none; otherwise the behaviour is undefined |
| B3 | The array of `fmemopen` has room for its size, and only the stream uses it. The program need not have given its bytes a value: they then have an unknown one, which Rust can only say with an empty `asm!`. As with musl, a program that moves past the end and then writes makes the bytes between readable. An array that is opened to read may be constant. The stream then has a right to write that it must not use, and only its flag `F_NOWR` keeps it from the write function: that is not proved | stream (`valued`) | none |
| B4 | `read` and `readv` change only the memory that they are given, and `writev` reads only that. What they say about the number of bytes is not believed before it is compared | stream (`kernel_read`, `kernel_readv`, `kernel_writev`) | `stdio/ops.c` (files, pipes, `/dev/full`, signals) |
| B5 | The read function of `fopencookie` writes only to the memory that it is given. What it says is compared. It does not use the stream that it serves | stream (`Reader::call`, `File::buffer`) | `stdio/ops.c` (errors, nothing, and less than asked); no test claims too much, musl would leave its buffer |
| B6 | `memcpy`, `memmove` and `memset` do what C says | stream (`copy`, `copy_within`, `zero`) | `tests/aarch64/memstr` |
| B7 | `malloc` gives a new block or null. `realloc` keeps the contents, or gives null and keeps the block. A block belongs to this unit until it is freed or its address is stored for the caller | stream (`allocate`, `resize`; `enlarge` and `give_back` in `wide_scan.rs`) | `stdio/ops.c`; alloc proves it of the allocator of velc, but no proof joins the two units |
| B8 | One operation at a time uses the buffer, because it has the lock of the stream or its caller promises it. No reference to the buffer outlives the operation | stream (`File::buffer`; `Stream::new` in `reads.rs` and `Input::new` in `wide_scan.rs`, the only ways to the functions that need the lock) | none. The lock is proved, but not that an operation has it |
| B9 | No object is larger than `isize::MAX` | stream (`lent` in `buffer.rs`) | none; Rust and C both promise it |
| B10 | The arguments of a `printf` or `strfmon` are of the kinds that the format names, and each pointer leads to such a string or object, which nobody else changes. The array has a place for each element of the output and for the zero behind it, but not more than the size in the call; the elements need not have a value. Since no proof says how long the output is, `printed`, an unsafe function, promises the places of one piece right before it is stored. It takes the piece itself, so its length is no free number, and the right counts the places that it gave, so each is given once; an array of this unit has all its places from the start. What is left is that the array of the C caller has these places. They count also when the call fails because a field is longer than `INT_MAX`: the array then gets the start of this field, as in musl. If it has not, or if another piece is stored, false follows from `printed`, and no proof about this printf means anything. The same holds for `promised` and an object that is not there. The first element of a string is there unless the precision is zero. A string ends with a zero or is as long as the precision asks: for `%s` as many bytes, for `%ls` the elements in front of which there are fewer bytes than the precision, and in a wide format for `%s` the bytes in front of which there are fewer characters. A wide string and the object of `%n` are aligned and not null. These pointers come out of the argument list, so `promised` assumes it as in I1. Each of these rights is given once. The same holds for the arrays and objects of a wide `scanf`, each of which has room for the width in the format and a zero, or for a long double at a multiple of 16 with the modifier `L`; the text of `swscanf` ends with a zero | stream (`printed`, `whole` and `grant` in `sink.rs`; `Args` and `promised` in `arguments.rs`; `letters` in `narrow_wide.rs`; `letters` and `letter` in `wide_print.rs`; `run`, `text` and `number` in `wide_scan.rs`) | `tests/printf`, `pos-printf`, `swprintf`, `fwprintf`, `wide`, `strfmon`, `aarch64/scan` |
| B11 | `wctomb` and `wcrtomb` store at most four bytes, and the number for one character stays the same during a call, for the locale does: no other thread calls `setlocale` during a printf, and a write function of the program (`fopencookie`) does not change the locale of the thread. This is only a promise (`locale` in `narrow_wide.rs`); that the number is not used after the call, by another thread or for a later call is proven (`Here`). `mbrtowc` stores one character and one state. `strchr`, `wcschr` and `btowc` only read. The text of `strerror` stays until the next call. The code for floating output in decimal has no proof. It prints only through `Out`. Its only unsafe parts are the asm of `float_fmt.rs`, which reads the rounding and the masks of the floating point unit and records exceptions there; the only memory that it touches is variables of its own | stream (`write_char`, `encodable`, `decode`, `single`, `has_dollar`, `widened`, `error_text`, `decimal`, `long_decimal`; `rounding`, `raise_hex_flags_masked`, `wide_signaling_load`, `raise80_invalid`) | `aarch64/fmtfp`, `locale`, `tests/printf` |
| B12 | The pointer of `getdelim` is null or a block of the allocator, of at least the size beside it and at most `isize::MAX`, which nobody else uses. The two variables are not in it, in the buffer, or in each other. The right to change the block is made once for each call and knows how many of its bytes have a right: nobody has one to a byte behind the size beside the pointer, and `resize` takes all of them. The array of `fread` has room for what is asked. The read function of a stream without a buffer of this unit stores no more than it is asked for, and neither it nor the write function uses the stream itself: after a byte from it there is room to put one back | stream (`block`, `resize`, `pull`, `underflow` and `send` in `reads.rs`, `__velc_raw_getdelim`, `__velc_raw_fread`) | `stdio/ops.c`, `tests/stdio` |

### When a stream lock may be elided (B8)

An operation may borrow a FILE without taking its lock only if there is no
peer **and the code until the end of the borrow cannot run the program**.
This is a requirement on the implementation, not a promise that the process
stays single-threaded. `MODE` changes before the first peer starts; only the
current thread could start it. Signal handlers are outside this argument:
stdio is not async-signal-safe. This inventory is not a Verus proof of B8.
In particular, [the archive](structure.md#c-names) can bind compiler copies
to a program's `memcpy` or `memmove`. B6 specifies their memory effects,
not whether they call back. Such a copy could call `fopencookie` or start
a peer after the elision decision. Setting `SHARED` then is too late for
the current operation.

`fopencookie`, `open_memstream` and `open_wmemstream` set `SHARED` before
linking the new FILE. No close or fork clears it. This excludes all four
cookie hooks and both growing backends (including `realloc`) from every
elided operation, including registry walks. The guard covers the entire
operation, not just a call to the backend. On ordinary streams `getdelim`
(including `getline`), `fgetln`, wide scanning and `freopen` take the real
lock even on the first call. Narrow scanning uses the manual lock. `popen`
locks the registry before `fdopen` allocates. A replacement allocator can
therefore call `fopencookie` under a real lock, not an elided one.

The remaining elision sites, including aliases and their callers, are:

- `with_output!` and `HeldFile`: `fputc`, `putc`, `putchar`, `fputs`,
  `puts`, `fwrite`. `with_lock!`: `fgetc`, `getc`, `getchar`, `fgets`,
  `fread`. These include `getw` and `putw` through block I/O. The possible
  backends are descriptor I/O (private plain system calls, with a terminal
  probe on the first stdout write) and fixed `fmemopen` storage. Buffers
  are static, in the allocation made before `link`, or supplied by the
  caller. Starting I/O neither allocates nor asks the caller to fill one.
- `locked`: `ungetc`, `ferror`, `feof`, `clearerr`, `fileno`, `fflush`,
  `fseek`/`fseeko`, `ftell`/`ftello`, `fgetpos`, `fsetpos`, `rewind`;
  `fwide`, `fgetwc`/`getwc`/`getwchar`, `fputwc`/`putwc`/`putwchar`,
  `ungetwc`, `fgetws`, `fputws`. They use the same backends, FILE fields,
  positioning syscalls and local character conversion state.
- `vfprintf`/`vfwprintf` and their frontends, `err`/`warn` output,
  `psignal`/`psiginfo` and `perror`: formatting uses stack storage and
  the same output path. There are no registered format handlers. Message
  lookup reads existing locale maps. `vasprintf` allocates outside these
  guards. Exit from `err` follows guard release.
- `link` and `unlink` only change the list. `fflush(NULL)` (also `_flushlbf`)
  visits the standard output streams and walks the list with per-stream
  guards. `fclose` flushes and closes under guards, then unlinks and drops
  those borrows before `free`. Exit takes real registry and stream locks.
  The separate `system` lock covers signal setup, spawn without file
  actions and wait; the command runs in a different process after exec.

A genuinely unlocked entry needs the caller's exclusive right to this
stream. It does not obtain one by observing `alone()`.

## Regular expressions

The memory inside the engine is proved from the promises of the allocator (R5). The
rest is what the program promises. The proof of `regcomp` shows of the `regex_t`
exactly what R2 and R3 take for granted: a null pointer, or a block with a value
and the right to free it (`Slot::whole`).

| | assumption | used by | test |
|---|---|---|---|
| R1 | The `regex_t` of `regcomp` may be written, and nobody else uses it. It need not have a value | regex (`fields`) | `regex/edges.c` (no byte outside), `regex/memory.c` (filled with 0x55) |
| R2 | The `regex_t` of `regfree` is as the last `regcomp` or `regfree` left it, nobody else uses it, and no copy of it is used afterwards | regex (`kept`) | `regex/memory.c` (every block freed once, also if an allocation fails) |
| R3 | The `regex_t` of `regexec` was filled by a `regcomp` that succeeded, and nobody changes it during the call | regex (`lent`) | `regex/cases.c`; otherwise the behaviour is undefined |
| R4 | The pattern and the subject are strings that nobody changes during the call. The array of matches has as many elements as the call says and the buffer of `regerror` as many bytes, and nobody else uses them. Verus cannot check that the unit takes each array only once: `lend` for the same array a second time would be a contradiction, so `publish` and `cut` are its only callers, once in each call | regex (`string`, `lend`) | `regex/edges.c` (each in front of a page without access) |
| R5 | `malloc` and `realloc` give null or a new block, aligned to 16 bytes, and a failed `realloc` keeps the old one. `wctype` reads no byte behind the end of a string | regex (`class_of`; `obtain`, `resize`, `release` in `crates/velc-base/src/heap.rs`, which `netdb`, `resolver`, `env`, `ifaddr`, `accounts`, `ftw`, `search` and `avl` include; `calloc` gives zero bytes, which are null pointers: `zeroed` in `crates/velc-search/src/table.rs`) | `regex/blocks.c`, `regex/edges.c`, `gaps/addrinfo.c` |
## The allocator

The right to a block comes from the kernel and goes through the allocator to the
C caller and back. The proofs follow it, except in these places.

| | assumption | used by | test |
|---|---|---|---|
| A1 | `mmap` without a fixed place gives zero bytes that nobody uses, not at address zero, from a multiple of 4096 on, and not up to the last address. `munmap` ends only the mapping that it is given. `mremap` keeps the bytes and gives a place that nobody else uses; after an error nothing has changed | alloc (`map`, `unmap` in `memory.rs`, `remap` in `block.rs`) | `gaps/blocks.c` (zero, growth, errors) |
| A2 | The C caller gives back only a block that it got from this allocator and still has, once, and does not write in front of it. `malloc_usable_size` gets such a block or null | alloc (`returned` in `block.rs`; the entries `free`, `realloc` and `malloc_usable_size` make the right, once for each call) | none; otherwise the behaviour is undefined |
| A3 | Who has the lock of a class is the only one to use its state, and finds it as the last owner left it. The lock is proved to have one owner (lock), but that proof gives no right to other memory, and M3 is only searched | alloc (`open` in `guarded.rs`, for the key of the lock) | `gaps/blocks.c` (threads), orders `lock2`, `lock3`, bounded checks of a class |
| A4 | A pointer that is exchanged out of a place goes to one thread only, with the right that the thread before gave up with it | alloc (`Drawer` in `allocator.rs`) | orders `drawer2`, `drawer3`, with wrong versions |
| A5 | A class that a thread finds was written before, and stays for ever | alloc (`Berth` in `pool.rs`) | orders `berth2`, `berth3`, with wrong versions |
| A6 | A reference to a class that lives for ever is the right to read it at its address | alloc (`address` in `pool.rs`) | none; it is what a reference is |
| A7 | The runtime sets the thread register before anything allocates. The number found there may be any | alloc (`task` in `pool.rs`) | every program with threads |
| A8 | `memcpy` and `memset` do what C says (as B6) | alloc (`copy`, `zero` in `memory.rs`) | `gaps/blocks.c`, `memstr` |
| A9 | `__errno_location` gives the `errno` of the thread that calls it, which no other one uses. The right to use it (`Mine`) stays on the thread | the users of `velc-base/src/errno.rs` (`place`, `load`, `store`) | `gaps/blocks.c`, `entry_errno` of `tests/contracts` |

## Calls between units

A unit is compiled and verified alone. `crates/velc-base/src/contracts.rs` states the contract of a
call once, the caller assumes it and the definition is proved against the same text.

| | assumption | used by | test |
|---|---|---|---|
| U1 | The linker takes the definition that was compared. A program may bring its own `malloc` and `free`, which then have to do what C says | every `linked!` | `contracts.py --archive` finds one definition for each name |
| U2 | The caller's `Dealloc` and the allocator's private `Rest` represent the same right to a block. `own_errno` is the calling thread's `errno`; `terminated` is a string readable through its zero | `velc-base/src/words.rs`, `velc-base/src/heap/entry.rs`, `velc-alloc/src/blocks.rs` | one shared definition of each word; the correspondence of the two rights is trusted |
| U3 | An argument of size zero is not passed, so an `extern "C"` function with a ghost argument is the function that C knows | `malloc`, `free` | the object of the allocator is the same with and without them |
| U4 | A `plain fn` has no contract. It is called safe because nothing that it names is unproven or unsafe, apart from instructions that use registers only. The check goes by names and does not follow a pointer to a function | the functions of `math` | `contracts.py --wrong` |
| U5 | The members of `libc.a` do what the objects of the units do, which the proofs and most tests are about. `tools/split_unit.py` cuts them and is not proved | every static program | `tools/archive_check.py` compares each archive before it is installed or packed; `tests/archive/needs.py` runs programs with both |
| U6 | `tools/archive_check.py` sees each difference that matters: every section, relocation and symbol of an object is in the members once, apart from the copies that it lists. It believes that a linker uses nothing else of an object. What it does not know (thread-local storage, indirect functions, other bits of a symbol, sections that look the same) it refuses | U5 | `tests/archive/wrong.py` |
| U7 | An optional function is loaded whenever it is needed. The check follows the names from the state of the function and from a list of the functions that need it (`NEEDS`). That the list is complete is only read from the source | `exit`, `close`, `fork`, `gettext` and all text that a locale translates | `hooks.py`, `needs.py` in `tests/archive`, whose [README](../tests/archive/README.md) has the reason for each function |

## Crates that import each other

| | assumption | used by | test |
|---|---|---|---|
| R1 | Verus believes what the file `.vir` of a lower crate says about its contracts, without looking whether that was proved or belongs to the library beside it. `tools/crates.py` stands for that. A crate may trust only what `verification/static.py` records for each file, its shared folders included. Before a crate is proved, and before and after each unit that imports crates is, the seal of each crate below has to agree with the files as they are: `verus`, `rust_verify`, Z3, vstd, the driver library of rustc, `libcore`, the flags, every file of the crate, the seals below it, and the `.vir`, the object and the metadata that came out. A seal is written only if Verus was the pinned version, ended without an error and proved the whole crate, if the compiler read no file from outside of the crate but the libraries, and if no file changed meanwhile; otherwise nothing of the crate stays. The environment is cut down to the paths of the tools. **Not checked**: the rest of the toolchain (LLVM, the launcher of rustup, Clippy), the system below it, and somebody who writes a seal himself or changes a file between two checks. It finds mistakes and stale files, not an attack | every crate of `crates.tsv` that is built, and every unit: `Crates.imports` is the only place that gives them a `.vir` | `tests/crates/run.py`: false, exchanged and older files are refused, for a crate, for a unit and for the libraries (`Crates.objects`), no other tool passes a `.vir`, and trusted code planted in `velc-base` or its folders is refused; a build of all crates starts from an empty directory |

## ELF files and the start of a process

Used by the dynamic linker (`crates/velc-ldso/src`). What a file says before it is mapped
is never taken for granted. After that musl believes it.

On x86-64 every mapped file, and the program that the kernel mapped, is checked once
before it is used (`audit.rs`). Verus proves for every content that the checks read only
memory of the object, and for an object that passes (`settled`): the dynamic section at
its address ends, its tags give the tables, these keep `Image::describes`, and every
relocation in the table at that address names a symbol and writes into a writable segment
and into none of the tables, the dynamic section, the program headers and the path of the
interpreter. Segments must lie where the file has them, page by page.

What is asked after the relocations (the bytes of a copied symbol, whether a function is
code, whether `DT_DEBUG` can be stored, the owner of an address) is answered from the
segments that the checks found. No proof joins the checks and this later use, because the
objects are not proved, so E3 to E6 stay assumptions on x86-64 as well; the checks and
`tests/loader/crafted.py` are the evidence. Nobody knows whether the definition of a copied
symbol is the right one, only that its bytes can be read. The interpreter itself and the
vDSO are not checked.

On AArch64 the linker believes a mapped file as musl does. A file that breaks E3 to E6 can
make it read or write anywhere. Two things are looked at on both machines: a copy
relocation needs a definition that lies elsewhere, and `DT_DEBUG` is stored only into a
segment that is writable.

| | assumption | used by | test |
|---|---|---|---|
| E1 | `mmap` without a fixed place gives a range that nobody uses and that starts at a multiple of the page size of the kernel. The `page` given to `map` is that size (AT_PAGESZ); this is an obligation of the caller, and only zero is refused at run time. With a fixed place, `mprotect` and `munmap` change only the pages they are given. `read` and `pread` store no more than was asked and return how much | `map`, `reserve`, `replace`, `open_up`, `unmap`, `read_head`, `read_on`, `read_at` in `mapping.rs` | `dynamic/cases.py` |
| E2 | The bytes that `mmap` shows can be read and, in a writable segment, written. If the file is too short for them the process ends with SIGBUS, as with musl | `clear`, `word` in `mapping.rs` | none |
| E3 | The symbol, string, hash and version tables of a mapped object keep what `Image::describes` says: numbers in them name symbols of the table, chains end, names end. A relocation names a symbol of the table. That the tables are not null, aligned and do not wrap is a `requires` clause (`placed`, `reaches`), which the unverified callers have to keep | `image`, `image_with` in `tables.rs` | none; undefined with musl too |
| E4 | A dynamic section starts at a multiple of eight. It still ends after the relocations of the object, and it can be written where `DT_DEBUG` is stored, as the header of its segment says; that it ends inside the range is checked when the file is mapped, but not of the program, the interpreter and the vDSO, which the kernel mapped | `vector`, `vector_mut` (`ended`, `lent`) in `records.rs` | `loader/crafted.py` (read-only section) |
| E5 | The dynamic section gives the right place and size of relocation tables and function arrays, each starts at a multiple of eight, and relocations do not change them. On x86-64 the check looks at all of this; AArch64 reads such a table with whole words, so an address that is no multiple of eight works there, but the proof does not speak about it | `words` (`given`) in `records.rs` | none |
| E6 | The bytes that a relocation names, as many as its type needs, may be read and written, and nothing else uses them meanwhile; a type that nobody knows names none. For an import that a later load defines RELRO is opened again. The definition of a copied symbol has the size that the symbol has here; that it exists and lies elsewhere is checked. That the numbers given to `Relocation` are those of the object and of the definition is only read in `reloc.rs`. For the relative ones it is proven that each one that the table names is done, once in a call and with one base (`Work` in `relr.rs`); that this is the base of the object with this table (`table_of`), and that each table is given once, is only read in `reloc.rs` and `start.rs` | `adjust`, `settle` in `relr.rs`, `target`, `source` (`named`, `defined`) in `stores.rs` | `loader/crafted.py`; musl has the same assumption |
| E7 | The auxiliary vector and the words below it on the first stack are as the kernel makes them, AT_PAGESZ is there and is the page size of the kernel, and AT_PHDR, AT_PHNUM and AT_PHENT describe the program headers. Those of a mapped file were checked | `process`, `vector`, `headers` in `records.rs` | every program |
| E8 | Memory from the allocator has the size that was asked for, is aligned to 16 bytes and belongs to the caller; zero bytes are a value of the types stored there | `cells` in `shelf.rs` | `gaps/blocks.c`; alloc proves the size and the alignment, but no proof joins the two units |
| E9 | One thread at a time changes the list of objects and what belongs to them: startup has one thread, later the lock of `run.rs` is held, and a second one for `visitor` and `constructed`. As in musl, `dl_iterate_phdr` reads the number of loads, and `queue` the `visitor`, without the lock that their writers hold | the callers in `api.rs`, `load.rs`, `reloc.rs`, `run.rs`; no proof uses or shows it | `dynamic/cases.py` (threads, fork) |
| E10 | A C string of a caller is what its type says | `string` in `tables.rs` | none |
| E11 | x86-64: the kernel maps an object as its program headers say, if they are `arranged`: each address has the same place in its page as the offset has, the file has the bytes, or for a writable segment without bytes the page in which it starts, and no segment reaches into a page of an earlier one. Then the bytes of a readable segment are there, except at address zero, and without a write they stay as they are. All of the object is writable while relocations of the code are applied, if `mprotect` said so (DT_TEXTREL). `fits` proves that the headers are `arranged`; for the program, that the file has the bytes was checked by the kernel | `Memory`, `row`, `memory` in `audit.rs`, `file_size` in `mapping.rs` | `loader/crafted.py`; `tests/loader/damaged.sh` damages each word of the metadata of a component in turn |
| E12 | x86-64: nobody writes to a file or cuts it while it is mapped, and until its constructors run only the relocations of the linker change its memory. The words of a writable segment, for instance the functions to call, are read again after the relocations | the same | none; a page that is gone ends the process with SIGBUS, as with musl |

## What comes from C callers, files and the network

What a file, a server or the kernel says is never taken for granted: the proofs of
`resolver` and `net` hold for every byte and every result of a system call. Lengths are compared
with the buffer first.

| | assumption | used by | test |
|---|---|---|---|
| I1 | An array of a C caller has the size that the call says, and nobody else uses it during the call. It need not have a value. A string has a zero, or as many bytes as a precision allows, and nobody changes it. The arguments of `scanf` are of the kinds that the format names, and each points to an object of that size. That the pointer is not null, that it is aligned and that the array does not wrap is no part of the promise but a `requires` clause, which verified callers show and the contract of a C entry repeats. Only the pointers that `scanf` takes out of its argument list are different: no caller shows that such a pointer is null or aligned for its type and does not wrap. `promised` assumes it, and if the program breaks it, false follows and nothing is proven any more. A named promise for each argument is not worth its size: which type a pointer has is known only while the format is read, so the C entry would have to promise a specification of the whole format and its positions, and each directive would have to be proven against it | `Args`, `promised` and `array` in `crates/velc-scan/src`; `lend`, `lend_valued`, `show`, `prefix`, `own_string`, `filled` in `crates/velc-base/src/caller.rs`, `named` in `crates/velc-linux/src/path.rs`, which `core` (`sort`, `path`, `integer`), `mb`, `scan`, `strtod`, `timezone`, `glob`, `dirfd`, `resolver`, `net`, `netdb`, `strftime`, `cat`, `execpath`, `procfd`, `confquery`, `velc-bytes`, `env`, `mntent`, `ifaddr`, `accounts`, `msg`, `dup`, `intparse`, `wintparse`, `getopt`, `temp`, `ftw`, `spawn`, `crypt`, `cryptmd5`, `cryptsha256`, `cryptsha512`, `posix`, `thread_meta`, `makeshim` and, for formats, modes and the strings of `printf`, `stdio` use | `aarch64/dns`, `gaps/resolver.c`, `wire`, `wire-comp`, `wire-records`, `strftime-l`, `wcsftime`, `gaps/addrinfo.c`, `gaps/bounds.c` |
| I2 | None any more. `res_query` with a buffer shorter than 8 bytes takes the code and the number of answers from its own copy; musl reads them behind the buffer | - | `aarch64/dns` (every size from 0 to 8 in front of a page without access) |
| I3 | A system call uses only the buffers that it is given | `crates/velc-resolver/src/kernel.rs`, `crates/velc-netdb/src/local.rs`, `datagrams` and `connect_to` in `standalone.rs`; `ask`, `control`, `new_pair` and `clock` in `crates/velc-net`; `crates/velc-cat/src/standalone.rs`; `target` and `places` in `crates/velc-procfd/src/standalone.rs`, `attempt` in `crates/velc-execpath/src/standalone.rs`; `entries` in `crates/velc-dirfd/src/io.rs`; `system.rs` in `crates/velc-ftw/src`, `kernel_fill` and `attempt` in `crates/velc-temp/src`, `ask`, `handler`, `set_handler`, `open`, `chdir` and `set_mask` in `crates/velc-spawn/src/child.rs`, `assign` in `crates/velc-setxid/src/standalone.rs`, `ask_directory` and `read_link` in `crates/velc-linux/src/path.rs`, `get_ioc` in `crates/velc-termios/src/standalone.rs`; `map` in `crates/velc-timezone/src/standalone.rs`, whose file nobody shortens | `aarch64/dns`, `gaps/resolver.c`, `gaps/bounds.c` |
| I4 | `inet_aton`, `inet_pton`, `if_nametoindex`, `mbstowcs`, `dn_expand` and `res_mkquery` stay in a string that ends and in an output of the size they are told | resolver (`conf.rs`, `name.rs`, `query.rs`). For `dn_expand` the unit `net` proves it, but no proof joins the two units. The same holds for `netdb` and the lookups of `resolver`, for those of `netdb` in the block of `hostent.rs`, `inet_ntop`, `if_indextoname`, `strtoul` and `strtol`; for `__velc_scan_float`, `__velc_scan_float80` and `__velc_scan_limbs` between `scan` and `strtod`; for `opendir`, `readdir`, `fnmatch` and `qsort` in `glob`; and for `getgrouplist` in `ask` of `crates/velc-setxid/src/standalone.rs` | `aarch64/dns`, `scan`, `gaps/globs.c`, `gaps/ids.c` |
| I5 | A file and a directory end, and the clock goes on. The proofs of `resolver`, `netdb`, `cat`, `scan`, `glob`, `dirfd` and `ftw` do not claim that their loops over files, streams, directories and datagrams end. As in musl, `receive_all` reads what is there without looking at the clock, so a flood of datagrams can keep a lookup longer than its timeout | `load`, `skip_line`, `from_hosts`, `reverse_hosts`, `receive_all`, `run`; `next`, `by_name`, `by_port` in `netdb`; `read_into` in `cat`; the loops of `scan` over an item; `search` and `walk` in `glob`; `collect` in `dirfd`; `next` and `iterate` in `ftw` | none |
| I6 | The table of `dn_comp` starts with the packet, its other places are in the packet or before it, and the bytes up to the new name have values. A handle for `ns_parserr` comes from `ns_initparse`, and its message has not changed | `compress` in `crates/velc-net/src/wire_comp.rs`, `ns_parserr` in `wire_records.rs` | `wire-comp`, `wire-records` |
| I7 | The caller of `strftime` gives the members of `struct tm` that the format uses a value, and a live locale or none. A locale that a program selects or gives to another function is one of `newlocale`, `duplocale` or the constants, and not freed yet. The texts of a locale or a time zone end with a zero and stay | `current`, `__newlocale`, `__duplocale` in `crates/velc-mb/src/locale_ext.rs`; `Date`, `seconds_of`, `words`, `own_format` in `crates/velc-strftime/src/standalone.rs` | `locale`, `strftime-l`, `wcsftime` |
| I8 | The environment vector and the auxiliary vector end as the kernel makes them, and so do `environ` and its strings, also where the program changed them. They do not change during a lookup. Each promise gives one right for one address, and every read needs the right to its own address | `slots`, `pairs` in `crates/velc-base/src/auxv.rs`, `string`, `environ` in `environment.rs` | `gaps/environ.c`, every program |
| I9 | `malloc` gives a new block of the size asked for, or none, and `realloc` keeps the contents | `allocate` in `crates/velc-bytes/src/dup.rs`, `block` in `crates/velc-cat/src/gettext.rs`, `enlarge` in `crates/velc-scan/src/text.rs`, `Copied` in `crates/velc-dirfd/src/names.rs`, `Pattern` in `crates/velc-glob/src/system.rs`, `obtain`, `resize` and `release` in `crates/velc-base/src/heap.rs`. What `freeaddrinfo` does with the chain of the caller is not proved | `gaps/addrinfo.c` |
| I10 | A handle for `catgets` and `catclose` came from `catopen` and is still open. The names of locales stay | `Handle::given` and `contents` in `crates/velc-cat/src/standalone.rs`, `catalog` in `gettext.rs` | `gaps/catalogs.c`, `locale` |
| I11 | `__velc_mo_translation` gives a part of the file with a zero behind it. The unit `mo` checks both, but no proof joins the two units | `translation` in `crates/velc-cat/src/gettext.rs`; `strerror_r` in `crates/velc-string/src/errors.rs`, which gets the text through `__mo_lookup` | `gaps/catalogs.c`, `gettext` |
| I12 | `environ` is null or an array of pointers with null at its end, each of the others is a string, and nobody else uses the array or changes a string during `setenv`, `putenv`, `unsetenv` or `clearenv`; the C standard asks the program to serialize them. Each call takes the array once. If `environ` is the vector of the last `setenv`, it is still a block of the allocator, and `realloc` keeps its records | `environment`, `enlarge` in `crates/velc-env/src/decisions.rs`. The list of the strings that `setenv` allocated is a `static mut`, which the pinned Verus does not support | `gaps/environ.c`, `tests/env` |
| I13 | `getline` gives a block of the allocator with as many bytes as it returns and a zero, and keeps nothing of it once its pointer is taken away. `fread` fills the whole buffer or says that it did not | `given`, for `Line::new`, in `crates/velc-accounts/src/records.rs`, called by `File::own_line` and `Reply::line`; `Line::bytes` and the drop of a `Line` rest on it | `gaps/accounts.c` |
| I14 | The arrays given to the functions of `velc-string` are as I1 says: each C entry states in its `# Safety` section what it needs, and makes one right for each array out of it. A destination does not overlap what is read, unless the function allows it. A wide string is aligned, and a string has at most `isize::MAX` bytes | the entries in `lib.rs`, `extended.rs`, `compatibility.rs`, `errors.rs`, `wide.rs`, `wide_ops.rs` and `width.rs` of `crates/velc-string/src` | `aarch64/memstr`, `strings`, `wide`, `wideops` |
| I15 | The same for `velc-mem`, but there is one right for all memory of a call, since `memmove` may get ranges that overlap. `memchr` and `memccpy` need the bytes up to the first match only | `lent` in `crates/velc-mem/src/lib.rs` | `aarch64/memstr` |
| I16 | Memory has pages of at least 4096 bytes and is readable as a whole page. On AArch64, 16 bytes in the page of a byte of the caller may be loaded, and nothing is concluded from those that are not promised | `quiet_marks`, `stop_marks`, `zero_marks` in `crates/velc-string/src`, `key_marks` in `crates/velc-mem/src/compare.rs`, `odd_marks`, `zero_marks`, `widen`, `widen8`, `widen4` in `crates/velc-mb/src/wide16_aarch64.rs` | `aarch64/memstr` (strings that end at a page that cannot be read) |
| I17 | On x86-64 all processors of a process say the same with CPUID, and the kernel saves the registers that XCR0 names | `identify`, `saved_state`, `remembered` in `crates/velc-mem/src/lib.rs` | none |
| I18 | The comparison function of `qsort_r`, `qsort` and `bsearch` returns and writes no element (C 7.24.5). For every such function the proof shows that nothing outside the array is used and that the elements end as a permutation of what they were | `raw_compare`, `raw_search_compare` in `crates/velc-sort/src/lib.rs` | `sort`, `sort-adaptive`, `sort-search` |
| I19 | Its answers depend only on the bytes of the elements and follow one total order during the call, and for `bsearch` the array is sorted for the key. This is no assumption of the proof but a condition of its result (`ordered`, `steady`, `sorted`): only then the array ends sorted, and an element that equals the key is found. POSIX and musl ask for the same | `Answers` in `crates/velc-sort/src/lib.rs` | `sort`, `sort-search` |
| I20 | No array of a C caller is larger than `isize::MAX` bytes. `strftime`, `wcsftime`, the functions of `mb` for strings and those of `netdb` and `accounts` with a buffer take a larger size, such as `SIZE_MAX`, as 2^60 - 1 elements, and `ttyname_r` as 2^32 and its low 32 bits, which are all that the kernel looks at. The results are those of musl | `extent` in `crates/velc-base/src/caller.rs`, `ttyname_r` in `crates/velc-procfd/src/standalone.rs` | `gaps/bounds.c` |
| I21 | The template of the `mkstemp` family is a string that may be written, and nobody else uses it during the call | `writable` in `crates/velc-temp/src/tempfile.rs` | `gaps/names.c` |
| I22 | A `posix_spawn_file_actions_t` was made by its `init`, only these functions changed it since, nobody else uses it during a change, and no copy of it is used again. The parent waits while the child reads it. The path of a program is a string, its vectors end with null. `init`, `destroy`, `add` and `Walk::new` take the list in one place each | `field`, `kept`, `lent` in `crates/velc-spawn/src/actions.rs`, `search` and `execute` in `child.rs` | `gaps/spawn.c`; otherwise the behaviour is undefined |
| I23 | The root that a program gives to `tsearch`, `tfind` or `tdelete` is null or what these functions left there last, `twalk` and `tdestroy` get such a root or a node below it, and nobody changes the tree meanwhile. The comparison takes the key of the call and each of the tree (`Order::takes`), the function of `tdestroy` each of the tree (`Heir::takes`), that of `twalk` each node, and none calls this family for the same tree. Verus cannot check that a call takes the tree only once; `search`, `delete` and `look` do it in one place each. That the comparison is an order is a condition of the statements about keys only, not of those about memory | `kept`, `lent`, `seen`, `given` in `crates/velc-avl/src/tree.rs`, `order.rs` | `tests/avl`; otherwise the behaviour is undefined |
| I24 | The object of `hsearch_r` is null or what `hcreate_r` and `hsearch_r` left there last, one thread uses it at a time, and each key is a string that does not change or go away during the call and, if the call enters it, while the table has it (`lend`, once in `search`). A key that is only looked up may change after the call: a later one at the same place has bytes of its own (`Lent`). `make`, `free` and `search` take the table in one place each | `field`, `kept`, `lend`, `key` in `crates/velc-search/src/table.rs` | the tests of `search`; otherwise the behaviour is undefined |
| I25 | The array of `lfind` has as many elements as the call says, and that of `lsearch` has room for one more. The comparison takes the key with each element (`Test::takes`), and the key of `lsearch` has the size of an element (`Test::sized`). That the array is not null and does not wrap is a `requires` clause, which the contract of the C entry repeats | `lend`, `matches`, `store` in `crates/velc-search/src/array.rs` | the tests of `search` |
| I26 | The C caller serializes `crypt`, and `setkey` and `encrypt`, which share a key; POSIX and musl ask for the same. The setting of `crypt` and `crypt_r` may be the last result, as in `crypt(key, crypt(key, salt))`: no byte of it is read any more when the new result is written | `shared` in `crates/velc-crypt/src/standalone.rs`, `stored` and `store` in `des.rs` | `gaps/crypt.c` for the setting; otherwise the behaviour is undefined |
| I27 | The list of `lio_listio` and `aio_suspend` has `count` entries, which nobody changes during the call. For `lio_listio` each is null or a control block without an operation in progress, and none is there twice (`Operation`, still `idle`). It stays valid until its operation is over; if the call waits, or tells the program about the end, until `outcome` has seen that end, because the batch looks at it then. For `aio_suspend` each stays valid during the call. The function of a notification may be called with its value once, and its attributes are null or valid until then (`Notice`). `lio_listio`, `aio_suspend`, `worker` and `waiter`, which are not proved, give these rights to the proven functions: once for a call, once for an operation, and `waiter` the ones that `delegate` got. No proven code can make or copy one | `Operation`, `Notice`, `outcome`, `sleep`, `begin`, `delegate`, `notify` in `crates/velc-aio/src/list.rs` | `gaps/aio.c`, `threads/aio_reuse.c`; otherwise the behaviour is undefined |

Tests named `threads/`, `stdio/`, `regex/`, `gaps/` and `dynamic/` are in the directories of
`tests/aarch64` with these names. `run.py` there runs them with musl and with
velc and compares the output.
