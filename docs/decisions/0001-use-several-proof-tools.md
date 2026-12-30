# 0001: Use several proof tools

**2026-12-31 · Adopted**

**Context.** A checked Verus body does not by itself establish a C entry's
validity, compilation, machine behavior, or the progress of a protocol.

**Tried and found.** Verus checks executing units, including atomic invariants;
verus-tla proves progress for five models from shipped transitions, under
fairness. AArch64 Kani checks Rust against independent models within harness
domains; its AVL, condition-queue and allocator checks already overlap Verus.
Loom searches small modeled schedules; the Python litmus tests check a different
aspect of weak memory. The view-library trial is not a shipped proof dependency.

**Good.** Independent specifications and tools can challenge an assumption
or a bad claim the first check accepted. The same implementation may be
checked more than once.

**Bad.** Bounds, stubs, model-to-code gaps and common specifications limit
independence. More tools cost review and CI time. A second solver does not
validate the first tool's encoding.

**Decision.** Keep the existing tools and deliberately seek overlap. Trial
stronger schedule and memory-model checks, unsafe execution checks, protocol
models, independent proofs and cross-checks of solver, code generation and
numerics. A trial is not adoption. Check shipped source or tie the model to it,
name the bound and trust, show an intended wrong version fails, and keep the
objects unchanged. Record adoption or refusal with evidence and cost.

**Revisit if** a check cannot reach the executing path, cannot reject its
control, relies on an incompatible model, or costs too much for the evidence
it adds. Move otherwise useful long sweeps off the push path.

**Evidence.** [Assurance inventory](../../verification/README.md),
[memory-model trial](../weak-memory.md),
[CI wiring](../../.github/workflows/ci.yml),
[candidate inventory at `a5b1b431`](https://github.com/mkusaka/velc/commit/a5b1b431bb7e47f5f06b2883d5a6bf06b04deeca019a5d96cb3bccce69293f3b),
[full run 52839832776](https://github.com/mkusaka/velc/actions/runs/52839832776)
(on the earlier landed revision, not this candidate).
