# 0007: Pin reviewed trust inputs

**2026-12-31 · Adopted**

**Context.** A function can keep its name and object bytes while an assumed
contract or stated coverage changes. Object equality does not review trust.

**Tried and found.** The gate fingerprints complete source and profile files,
covering trusted bodies and contracts, assembly, toolchain and proof inputs.
Wrong versions change a trusted postcondition, skip marker, CPU profile or
raw instruction. In an isolated wide-memory trial a removed alignment
requirement left rustc's object unchanged and Verus rejected the proof.

**Good.** An unchanged symbol name or binary cannot disguise a changed
review input. `--changes` reports file counts and selected metadata changes;
inspect the source diff for changed code and contracts.

**Bad.** File granularity can require review for harmless edits. A pin is a
review tripwire, not a signature or a proof of the trusted code.

**Decision.** Keep explicit approval in `reviewed.json`. Inspect the actual
source and the proposed manifest before repinning; never refresh it in a
normal build. Keep object equality and proof-negative controls independently.

**Revisit if** a finer safe identity handles macros and profiles without
missing changed trust, and rejects the existing negative controls.

**Evidence.** [Review discipline](../../verification/README.md#review-discipline),
[gate](../../verification/boundary.py), [negative checks](../../verification/negative.sh),
commit `a5b1b431`, [object-equality trial 52592154095](https://github.com/mkusaka/velc/actions/runs/52592154095).
