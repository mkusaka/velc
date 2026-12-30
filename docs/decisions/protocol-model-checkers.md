# Start cross-unit protocol checks with TLC

## Context

Verus checks executing steps of individual objects. The first cross-unit
model follows fork across library gates, the kernel copy and the atfork
registry. The gap is the composition, not another proof of a lock word.

## Trial

TLC v1.8.0 is MIT licensed. The release JAR's SHA-256 is pinned in the
workflow, and the bundled `tlc2.TLC -help` documents the JSON trace and
single-worker options used here. The model search generated 877 states
(624 distinct) at depth 48. TLC rejected forward prepare traversal and
reported a deadlock with allocator-first closing. It can also export
positive witness schedules by negating a cover predicate. See
[`fork.md`](../../verification/protocols/fork.md) for bounds and sources.

## Decision

Use TLC for the explicit finite search and the witness interface. It
exercises progress with fairness and provides traces easy to project onto
native calls. The hand-written abstraction is not linked to the source by
a refinement proof, and each new process or peer can multiply the number
of states. If the state space grows beyond CI's budget, keep the small
explicit run and try a bounded symbolic check on the larger model before
extending the regular job. Neither replaces native trace replay.

The native check consumes fixed projections that every TLC run compares
against its four witness searches. This avoids putting Java or the checker
into the native build jobs; a stale projection still fails the model job.
The revised finite search generated 879 states (626 distinct, depth 48);
all seven TLC invocations took 12 seconds locally. The replay does not
observe the actual closing and reopening of internal gates.

Evidence: `00ac3fe1` adds the first model and workflow (Actions run
`52848566270`). The follow-up adds the native replay and the `_Fork` control.
