# 0005: Share fresh CI artifacts

**2026-12-30 · Adopted**

**Context.** Building the same SDK in multiple suites paid for repeated
compiler and archive audits; serializing independent checks lengthened the
critical path.

**Tried and found.** The earlier matrix repeated the AArch64 library and
its audits. The replacement builds one SDK, separates test inputs from
build tools, starts Kani and wrong versions independently, and balances
mutants in four shards on each target. The x86-64 verify job emits all test
profiles once; suite jobs take those objects. The separate rule-based mutation
survey does not gate on every survivor.

**Good.** Consumers of shipped artifacts test the same fresh bytes for their
target and profile. Kani and x86-64 proof mutants do not consume those artifacts;
fuzz tests also build instrumented units. Prior-run caches are for work jobs,
not a substitute for release verification.

**Bad.** Packaging and transferring artifacts still costs time. Reducing
one job's elapsed time is not evidence for total queue or wall time.

**Decision.** Share only same-run release artifacts, preserve all checks,
and start object-independent checks in parallel. Retain full integration
mutants. A dependency-selected push sweep was proposed but not adopted;
indirect calls were an open risk, and no final reason was recorded.

**Revisit if** matched runs show transfer dominates or a safer partition can
reduce time while the incomplete/stale controls still fail.

**Evidence.** [CI workflow](../../.github/workflows/ci.yml), commits
`837d6437`, `a2e86c9b`, `c885ab20`; [before 52573620046](https://github.com/mkusaka/velc/actions/runs/52573620046),
[full run 52839832776](https://github.com/mkusaka/velc/actions/runs/52839832776)
(not a matched queue benchmark).
