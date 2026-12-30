# 0014: Allow page-local assembly reads

**2026-12-30 · Adopted under I16**

**Context.** A C string promises bytes through its terminator, not a full
vector. An aligned word can include neighboring bytes without crossing a
page; that does not make them part of the C object.

**Tried and found.** The page-local scanner shares checked decisions across
targets, using aligned SSE2 observations on x86-64. Guard-adjacent and
changed-neighbor tests check that excluded lanes do not affect results.
The proofs use masks and only permitted bytes on the result path.

**Good.** Whole blocks can avoid scalar work while keeping the C extent
and result rule. The machine exception is confined to named instructions.

**Bad.** This depends on readable page geometry and raw assembly semantics;
a successful guard test is not a proof of object provenance. A Rust
reference, typed load or `readonly` annotation does not permit the read.

**Decision.** Under I16, read an aligned 16-byte block only in the page of a
promised byte. Let no result depend on bytes outside the promised range.
Keep this exception to the documented assembly paths; other loads and all
writes need their actual C extent.

**Revisit if** another target or instruction changes the machine premise, or
an equally fast bounded implementation removes the assumption.

**Evidence.** [Assumptions I14–I16](../assumptions.md#what-comes-from-c-callers-files-and-the-network),
[x86-64 guard/differential tests](../../tests/strings/differential.c),
[AArch64 memstr](../../tests/aarch64/memstr), commit `35b7b8ef`.
