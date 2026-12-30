# 0027: Put allocator tables in BSS

**2026-12-30 · Adopted after earlier trials**

**Context.** Initialized allocator tables imposed file bytes on small
programs that happened to link allocation.

**Tried and found.** Earlier BSS layouts saved about 59 KB in the tested
malloc links but slowed allocation. Even the table variant measured
13.078–13.297 ns versus 12.459–12.665 ns for the x86-64 100-byte pair.
The later class and tier BSS change was integrated; the handoff records
about 58 KB less in affected links. These are different trial snapshots,
not a matched before/after timing for the integrated change.

**Good.** Zero-initialized state no longer makes every affected static file
carry a large initialized table.

**Bad.** Moving bytes to BSS does not make runtime memory free; changing
layout or setup can cost time. The record does not give a final matched
speed delta for the integrated version.

**Decision.** Retain the integrated BSS tables, not the earlier table
versions as tested. Review future changes against linked size and native
allocation timing, not section size alone.

**Revisit if** new matched timing shows an unexplained regression or a
smaller layout preserves the gains with less runtime or resident cost.

**Evidence.** [Earlier comparisons](../handoff-evidence-20261230.md#measurements-worth-retaining),
[later handoff](../handoff-20261229.md#resume), commits `a9ff28eb`, `c18668ec`.
