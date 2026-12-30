# 0004: Land only the reviewed, tested SHA

**2026-12-30 · Adopted**

**Context.** Proofs, checked evidence and a review of trusted code apply to a
candidate tree, not to the topic branch name or to a later merge result.

**Tried and found.** The workflow checks the complete expected job set. It
recognizes a narrow prose-only exception, but main will not credit such a
run as full evidence. In the observed handoff, full check run 52839832776
and the abbreviated main run 52846234750 name the same commit.

**Good.** The integration evidence is tied to the actual shipped candidate;
main need not repeat a full run already made on that exact SHA.

**Bad.** A review or test result becomes stale after an edit; green work
runs and skipped jobs are not substitutes. A full candidate run costs more
than a focused test and may wait for both architectures.

**Decision.** Independently review the candidate, including trust changes,
then require full CI on that exact commit before advancing main. Treat
incomplete and stale results as no evidence.

**Revisit if** an alternative gate can bind the same reviewed tree to the
same complete results without losing coverage.

**Evidence.** [Handoff](../handoff-20261229.md),
[CI workflow](../../.github/workflows/ci.yml), commits `637006e9`, `c885ab20`,
[52839832776](https://github.com/mkusaka/velc/actions/runs/52839832776),
[52846234750](https://github.com/mkusaka/velc/actions/runs/52846234750).
