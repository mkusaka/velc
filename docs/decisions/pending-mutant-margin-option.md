# Measure solver margin on demand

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
