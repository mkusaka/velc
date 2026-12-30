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

Evidence: the changeset adding this record contains the model, configs
and workflow. Action timings and the next tool trial are pending.
