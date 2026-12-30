# 0003: Move units bottom-up

**2026-12-28 · Superseded as a work order by
[0002](0002-work-in-vertical-slices.md); crate design retained.**

**Context.** Units mixed C declarations with shared files and duplicated
proof inputs. The new layout needed downward Rust imports and the old ABI.

**Tried and found.** A five-unit prototype built as ten crates. Imported
`.vir` files needed sealing; macro changes were not captured by `.vir` alone.
Cutting by section provided most of the archive-size benefit without a
crate move. An early cut silently lost output. Four subsequent base moves
compared the old and new objects on both targets.

**Good.** Low crates own rights, locks and reusable contracts; Rust imports
make dependencies explicit. Thin C entries preserve the link surface.

**Bad.** Lower-crate changes trigger reproof above them. Alias placement,
optional hooks, early startup and entry jumps cannot be moved by a blanket
mechanical rule.

**Decision.** Use the documented 14-crate assignment and downward edges.
Split the mutex and condition parts of `wait` around thread creation, keep
pre-relocation code isolated, and route C names through `velc-c` except the
listed allocation, alias/data, hook and assembly exceptions. Check the
assignment table for file-level moves. Initially move in dependency order;
[0002](0002-work-in-vertical-slices.md) replaces that schedule.

**Revisit if** matched edit and clean builds justify different boundaries,
with no ABI, size, speed or trust regression.

**Evidence.** [Structure](../structure.md), [assignment](../porting/structure/assignment.tsv),
commits `170438b8`, `f19426a2`, `a1c8026c`,
[base comparison 52487028235](https://github.com/mkusaka/velc/actions/runs/52487028235).
