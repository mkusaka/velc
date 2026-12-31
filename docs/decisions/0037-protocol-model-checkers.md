# 0037: Start cross-unit protocol checks with TLC

**2026-12-31 · Adopted**

## Context

Verus checks executing steps of individual objects. The first cross-unit
model follows fork across library gates, the kernel copy and the atfork
registry. The gap is the composition, not another proof of a lock word.

## Trial

TLC v1.8.0 is MIT licensed. The release JAR's SHA-256 is pinned in the
workflow. Upstream builds that file again with its commits (on 2026-12-31
with the same counts and verdicts here), so the workflow keeps the pinned
one in a cache; 1.7.4 does not change but has no JSON trace. Also, the bundled `tlc2.TLC -help` documents the JSON trace and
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
the seven TLC invocations of that time took 12 seconds locally; `947b8a4e`
added an eighth, the early unmask control. The replay does not
observe the actual closing and reopening of internal gates.

Evidence: the state counts and controls above are from local TLC trials.
`00ac3fe1` adds the first model and workflow; Actions `52848566270` was
cancelled before any steps and is not validation. Actions `52849510913`
passed the native replay and `_Fork` control on both CPUs at `2ac52de2`.
