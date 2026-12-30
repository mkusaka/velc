# 0008: Regenerate tables at integration

**2026-12-30 · Adopted**

**Context.** Shared generated tables conflict when independent slices both
change counts. A clean textual merge can still drop one target's entries.

**Tried and found.** An opt-in keyed merge and regeneration prototype replayed
historical merges. One run put `REGENERATE` in five outputs: checks rejected
those placeholders, and three generators restored the hashes. It did not
exercise the contract-test generator. The handoff records 29 math entry rows lost
in an integration and restored alongside thread rows; the four generators do
not recreate the entry table.

**Good.** One derived snapshot matches the combined source. Reviewed inputs
and approvals are visible in Git, and consumers can check the tables offline.

**Bad.** Generation alone cannot reconcile conflicting handwritten scope or
recover missing per-target entries. Artifact-only publication would lose
reviewable diffs unless retained separately.

**Decision.** Changes own their source rows; the integrator merges entries by
symbol and target, checks them against objects, and runs the ledger, proof-map,
linked-contract and contract-test generators on the combined tree. Check the
outputs and review trust separately; do not auto-approve pins.

**Revisit if** a different layout preserves all consumers, target rows and
before/after review evidence across historical conflict replays.

**Evidence.** [Handoff](../handoff-20261229.md), [migration evidence](../handoff-evidence-20261230.md),
[ledger tools](../../tools/ledger/README.md), prototype `8d936bd0`,
[regeneration run 52591327309](https://github.com/mkusaka/velc/actions/runs/52591327309).
