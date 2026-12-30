# 0024: Reject the incomplete regex prefilter

**2026-12-29 · Refused**

**Context.** Failed backreference searches can be expensive. The engine's
allocation and matcher work also affect linked size and compile time.

**Tried and found.** A prefilter tried to skip unpromising searches. The
prototype added 4,119 bytes and compilation took 1.5–2× as long in the
reported comparison. It was incomplete for an existing backreference
case. The change was archived, not integrated. A later change kept short
match tables on the stack instead of adding a prefilter.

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
