# 0024: Reject the incomplete regex prefilter

**2026-12-29 · Refused**

**Context.** Failed backreference searches can be expensive. The engine's
allocation and matcher work also affect linked size and compile time.

**Tried and found.** A prefilter tried to skip unpromising searches. The
prototype grew the code and slowed compilation in a reported comparison
that does not name its target. It was incomplete for a backreference case,
so it was archived. A separate later change used stack storage for short
match tables.

**Good.** The experiment isolated a possible way to reduce failed-search
work; the negative outcome identifies a cost and a required correctness test.

**Bad.** The extra work at regex compilation and incomplete semantics were
not a sound trade for the proposed search gain.

**Decision.** Do not ship the prefilter. Keep compile and execute costs
separate when measuring matcher changes.

**Revisit if** a prefilter preserves the complete existing match semantics
and wins with both costs and linked size measured on both targets.

**Evidence.** [Migration evidence](../handoff-evidence-20261230.md#measurements-worth-retaining),
[regex implementation scope](../../crates/velc-regex/README.md), commits
`b4992f4a` and `6968510b` (later stack-table change).
