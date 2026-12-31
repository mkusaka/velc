# 0118: Measure solver margin on demand

**2026-12-31 · Adopted**

**2026-12-31 · Trial**

[0108](0108-barrier-mutant-margin.md) found wrong versions that Verus refused
only after another proof attempt hit the resource limit. Ordinary mutation
runs report whether the right obligation rejects the edit. They do not tell
us how close one check was to losing that answer on either target.

Run `python3 verification/mutants.py --margin thread_sync_extra`, or start
`work.yml` by hand with the task `mutants` and the names
`--margin thread_sync_extra`; `tools/lab/run.sh` takes names only. This asks the pinned Verus for function counters, keeping the original
refusal checks and `--rlimit 50` on each wrong query. It reports the largest
failed function's total across attempts, not the sum over a whole crate.
A function total can include more than one query, so the margin is
conservative. Rust ownership rejections do not need an SMT counter. A
missing proof counter, any exhaustion, or a count over half the budget is
an additional failure, even if a fallback correctly rejects the edit.

The self-checks cover a count exactly at half, one count above it, a
successful unrelated function, an exhausted attempt before a valid
refusal, an unavailable counter, and non-SMT refusals. The flag is meant
for development sweeps before landing, not a new job or a change to
ordinary CI, the trust boundary, or runtime artifacts.

The unit of 0108 passes with it on both CPUs, 85 of 85 refusals and none over
half; its `register` from before 0108 fails on x86-64, although the refusal
itself is right
([52931842323](https://github.com/mkusaka/velc/actions/runs/52931842323)).

A sweep over `thread_sync_extra`, `velc-lock`, `stdio`, `thread_unit`,
`velc-thread` and `wait` refused 708 of 708 wrong versions on x86-64 and 709
of 709 on AArch64, without an exhausted query
([52939611647](https://github.com/mkusaka/velc/actions/runs/52939611647)).
Two were above half: the dropped wakeup in `leave` of `rwlock.rs` with 29.5
units on both CPUs, and the return of a sleeper that keeps its share in
`on_return` of `gate_state.rs` with 37.1 on x86-64 (24.7 on AArch64). Both
functions only pass the history of the lock on to step lemmas, so it is hidden
there as in 0108, one line each. Now they need 0.04 and 0.02 units on both
CPUs ([52944219396](https://github.com/mkusaka/velc/actions/runs/52944219396)
for x86-64,
[52959516601](https://github.com/mkusaka/velc/actions/runs/52959516601) for
AArch64). The next dearest refusal of the sweep needs 9.0.
