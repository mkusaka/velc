# 0015: Prove raw C entries with actual caller rights

**2026-12-30 · Adopted**

**Context.** Verifying an internal helper does not verify the raw C entry,
especially if the ordinary Rust wrapper invents a bound or an ownership right.

**Tried and found.** The thin wide-memory entries moved first, then entered
`verus!` with erased rights and the approved linker-attribute bridge. An
isolated wrong version dropped the alignment requirement: ordinary Rust
emitted the same object, but Verus refused the program. Per-target native
entry rows still have to be checked against the actual owners.

**Good.** Verus checks how a raw entry lends only the storage it needs and
can connect that right to a real implementation. `linked!` and `defined!`
share the signature and contract across C-linked units.

**Bad.** U1–U4 still cover linked identity, right correspondence, erased
arguments and plain functions. I1 and the entry-specific I assumptions
still describe what a C caller supplies; C cannot pass ghost tokens at runtime.

**Decision.** Verify the raw body where possible. Keep the real ABI, bounds,
matching aliases and zero-length behavior; use an internal proof obligation
rather than a larger C promise. Mark an ordinary entry as such if the checked
connection is missing. Move code separately from changing the contract.

**Revisit if** the pin handles linker attributes and cross-unit proof
composition directly, or the specific C contract cannot be represented
without an accurately identified gap.

**Evidence.** [Structure entries](../structure.md#entries), [U assumptions](../assumptions.md#calls-between-units),
[I assumptions](../assumptions.md#what-comes-from-c-callers-files-and-the-network),
[wide entry](../../crates/velc-c/src/wchar.rs), `e7b1fc4a`,
[wrong-version trial 52592154095](https://github.com/mkusaka/velc/actions/runs/52592154095).
