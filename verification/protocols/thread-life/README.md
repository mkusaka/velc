# Thread lifetime

Stateright explores the interleavings of a creator/disposer, one worker, and
its kernel exit. A second creation can reuse the first worker's slot and
stack; an already disarmed detached task can still be in its stackless exit
tail. The two generations may each start joinable or detached. A join can time
out once per generation and try again. A request can arrive at any modeled
step once the worker handle is public and joinable, from the original thread
while it lives and is neither in a join nor canceled in one, or from a running worker to a joiner.
A change to async delivery acts on a request that is already there. The joiner's mode is deferred and enabled. The worker can take
one deferred checkpoint or choose disabled or async delivery in its user
body. Terminal process exit represents the handoff to `exit(0)`, not the exit
handlers themselves.

The checks are finite-state safety and reachability checks, not a proof of
refinement or of eventual cancellation. The model uses one total order and
valid exclusive disposal rights. It assumes Linux's clear-tid write, futex
compare/wake semantics, that `vm::wait` makes the required mapping observation,
and the contracts of the runtime calls. A scheduling failure opens an abort
gate and waits for clear-tid; failed unregistration fails closed, leaking the
mapping rather than invalidating the kernel's address. No malformed input,
parent async cancellation inside non-async-safe calls, signal handler reentry,
user cleanup reentry or nonreturn, VM guests, real-time clocks, list-lock
contention, multiple simultaneous creations, competing disposers or weak memory
are modeled. A kernel exit without a registered address does not touch it. The
robust body is opaque and has a separate protocol boundary.

Files in the velc column are relative to `crates/`; functions are named instead of
lines, and those without a file are in `velc-thread_unit/src/standalone.rs`.

| Model action | velc source | musl 1.2.6 source and comparison |
|---|---|---|
| `Allocate`, `PlanError`, `Reserve`, `Clone`, `CloneError` | `create_held`; `__velc_thread_allocate` and `__velc_ld_images` in `velc-rt/src/lib.rs`; `Live::join` and `Live::undo` in `velc-lock/src/threads.rs` | `src/thread/pthread_create.c:237–321,348–359`; musl may put a small record/TLS inside a user-provided stack; velc always separates the record |
| `ParkGate`, `SleepGate`, `SchedError`, `Publish`, `ReleaseGate`, `WakeGate`, `ReturnCreate`, `Abandon` | `create_held`, `__velc_child_start`, `open_gate`, `abandon`; `__velc_thread_abandon` in `velc-rt/src/lib.rs` | `pthread_create.c:194–209,339–389`; musl gates explicit scheduling only and on rejection redirects clear-tid to the temporary startup word |
| `ChooseMode`, `RequestWorker`, `RequestJoiner`, `Checkpoint`, `DeliverAsync`, `FinishBody` | `__velc_cancel_checkpoint`, `deliver`, `pthread_cancel` and `pthread_setcanceltype` in `velc-thread_unit/src/cancel_modes.rs`; `__velc_child_start` | `src/thread/pthread_cancel.c` and `pthread_create.c:205–216`; same public deferred cancellation/result, not identical delivery windows |
| `SetDiagnostic`, `WorkerStep` diagnostic | `__velc_dl_post`, `__velc_dl_thread_cleanup` and `dlerror` in `velc-dl/src/standalone.rs`; `__pthread_exit` | `src/ldso/dlerror.c:19–56`; musl queues diagnostic text for a later free, velc frees it directly outside the list lock |
| `WorkerStep` cleanup, keys, last exit, unlink, clear user tid, robust, streams, TLS | `__pthread_exit` up to `__velc_tls_drop`; `release_image` and `__velc_tls_drop` in `velc-rt/src/lib.rs`; `Live::leave` in `velc-lock/src/threads.rs` | `pthread_create.c:54–151`; musl chooses last from the locked list, zeros the user tid under killlock, and unlinks after cleanup; velc decrements a separate reservation-aware count before unlink and later kernel exit |
| `WorkerStep` commit, publish exit, disarm, unmap; `DisarmError`, `KernelExit`, `OldExit` | `__pthread_exit` from the exchange of `phase` on, `mapping`; `__velc_unmap_exit` in `velc-thread_unit/src/clone.S` and `clone_aarch64.S` | `pthread_create.c:76–85,153–172,355`; detach selects the reaper by a CAS in both. Musl's clear-tid key is the thread-list lock; velc uses a word in the worker record and disarms it before self-unmap. Linux `exit_mm_release`/`mm_release` owns the write |
| `Join`, `Detach`, `Claim`, `WaitStep`, `Timeout`, `CancelJoin` | `wait_kernel`, `finish`, `join`, `release`, `__velc_detach` with its fallback to `finish`; `masked` in `velc-thread_unit/src/cancel_modes.rs` | `src/thread/pthread_join.c:8–35`, `pthread_detach.c:6–18`; musl waits for EXITED then synchronizes with the kernel-cleared list lock, without velc's claim word |
| `ExitMain` | the same `__pthread_exit` and `Live::leave`; the model collapses the original thread's cleanup | `pthread_create.c:54–111` |

`cargo run --locked -j 4 --manifest-path verification/protocols/thread-life/Cargo.toml`
checks lifetimes and reaches both reaper paths, a canceled claimed join, and
last-worker exit. The seeded wrong version of `finish` accepts `EXITED`
without waiting for `alive` to be cleared: the checker must reach unmap while
Linux still owns the clear-tid address of that generation. An earlier generation
may have ended normally in the witness. The write of zero is what the unmap must
wait for; the wake that the kernel sends after it uses only the address.

The checked two-generation schedule projects to `reuse.trace`. The native
replay uses one application-provided stack twice, which velc and musl allow
and POSIX.1-2024 section 2.9.8 does not (it forbids the region to be used again
even after the join), a static `dlopen` failure, and a
parent that posts cancellation before the first worker's explicit checkpoint.
It verifies the exact join results, clean TLS and dlerror state on each entry,
and one cleanup callback per worker, which runs only after the worker came to
its checkpoint: a cancellation that acts earlier fails the test. The native control skips the first
cancellation request and must complete with a normal, not canceled, result.
It does not observe the internal clear-tid write, allocator free, or virtual
address reuse of the record, and does not force a detached teardown race.
