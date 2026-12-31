# 0050: Aggregate progress for reader-writer locks and the VM gate

**2026-12-31 · Adopted**

The shared `Crowd` history records reader-writer acquisitions and releases,
so a separate transition system is unnecessary. The word view makes the
completion state of `pthread_once` impossible for this client. Under
continuous demand, weak fairness of release and admission suffices: with
no admission, the owner count never increases. At its least value, either
release forces a smaller count or an idle lock admits a caller.

The proof also constructs a fair run in which one writer parks, then two
readers alternately take and release the lock with counts `1, 2, 1, 2, …`.
Every release sees another reader, so the writer never becomes eligible.
This witness is for a private velc lock. In musl 1.2.6,
`pthread_rwlock_tryrdlock.c` ignores the waiter bit for admission,
`pthread_rwlock_trywrlock.c` requires zero, and `pthread_rwlock_unlock.c`
does not wake at `2 → 1`. The same schedule works there. Aggregate progress
is not individual reader or writer fairness.

For the VM gate, the existing lock invariant now records its projected
counts and completion observations in `vm_steps.rs`; previously it had
no shared temporal history. After arrivals stop, weak fairness lets
existing pins leave and pays wake debt. If an episode remains pending
when the gate stays empty with no sleepers, some waiter succeeds.
Observation fairness ends at the first new success; a one-wait trace
then stutters forever. The proof tracks a successful observation, not
thread identity, the order of the observation relative to the drain, or
the following mapping call.
If pins overlap forever, the count need not reach zero. `vmlock.c` in
musl 1.2.6 waits for the same zero and permits the same overlap.

Use the existing Verus-TLA ranking rules and WF1 plus checked history
prefix and suffix lemmas. `bash tools/lab/run.sh aarch64 liveness` runs
only this suite, or named models, in the existing work workflow. The
[full suite](https://github.com/mkusaka/velc/actions/runs/52856346056)
verified eight models and refused all 34 controls in 73.1 seconds with
four workers. The two reader-writer and three VM fairness omissions
failed their corresponding obligations. The
[base/head comparison](https://github.com/mkusaka/velc/actions/runs/52856706443)
found identical `thread_sync_extra` and crate objects on both CPUs. These
are unbounded temporal proofs, not measurements of scheduler fairness.

Review rejected perpetual observation fairness: the one-wait stuttering
proof refuses the wrong version that leaves observation enabled after
success. The [corrected run](https://github.com/mkusaka/velc/actions/runs/52859891536)
checked eight models and rejected 35 wrong versions in 81 seconds.
Manual model names are checked before opening the tool inputs; the
[dispatch control](https://github.com/mkusaka/velc/actions/runs/52859891517)
rejects `--help` instead of turning verification into help.

A per-caller result would need an execution model that remembers the
identity and eligibility of each waiter, and fairness for that caller.
Do not strengthen the aggregate scheduling assumptions into that claim.
