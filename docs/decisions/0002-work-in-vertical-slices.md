# 0002: Work in vertical slices

**2026-12-30 · Adopted.** Supersedes the work order in
[0003](0003-move-units-bottom-up.md), not its crate boundaries.

**Context.** A completed move did not, by itself, improve speed or prove
more of a C function. The migration had been organized around crate layers.

**Tried and found.** Bottom-up moves established shared contracts and sealed
crate imports. The next comparison followed real paths instead: baseline
stream output, allocation, synchronization and startup, then change and
measure the path on both targets. The handoff records slice changes already
landed, alongside remaining gaps, rather than treating a completed layer
as the outcome.

**Good.** Measures linked bytes and runtime behavior where the work matters;
checks caller and raw boundaries with the same feature.

**Bad.** Repeats dual-target setup and leaves old units beside new crates.
Not every entry can be closed without new trust; say where that happens.

**Decision.** Move only what the slice needs, prove and measure from the C
entry, and stop when further work needs a new decision or a new premise.
Use the old dependency order to constrain moves, not to schedule all work.

**Revisit if** paired slices show the move adds no proof or size value; then
favor an in-place proof and the smallest needed extraction.

**Evidence.** [Structure: vertical slices](../structure.md#vertical-slices),
[handoff](../handoff-20261229.md), commit `1f82f2a9`, paired survey runs
[52665779262](https://github.com/mkusaka/velc/actions/runs/52665779262) and
[52667113702](https://github.com/mkusaka/velc/actions/runs/52667113702).
