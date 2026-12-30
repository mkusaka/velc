# 0057: Run the pinned Gappa check in the full AArch64 numbers job

**2026-12-31 · Adopted**

The accepted roundoff trial ([0048](0048-gappa-kernel-roundoff.md)) checks the
binary64 evaluation bounds of seven selected arithmetic graphs and rejects
a deliberately false bound for each. Its self-pinning Ubuntu ARM64 run
52859215538 took 2.196 seconds including fetch and extraction. A change to a
source graph without a corresponding review must not silently reuse its model.

Run the existing command in the full AArch64 `numbers` job before the native
comparison tests. The step has a one-minute timeout and no continue-on-error
or fallback. The package pin, source pins, proof outcomes and wrong versions
all remain mandatory. Proof logs and generated certificates are kept in the
job's existing artifact directory; none go into a shipped object.

The batch is based on `work/land-89`: its approved log2 and hyperbolic source
pins match. A controlled change to the latter in a scratch tree was rejected
before any tool fetch, even in optimized Python. The workflow passed actionlint.
This is a check of roundoff relative to the modeled graphs, not a bound on the
complete library operations. The review manifest is left to the integrator.

The mask model is also cheap enough after review, but would gate the existing
source-to-model binding, not instruction execution. The pthread check is a
candidate for x86-64 (47 seconds) after review and a job-level cost check; its
AArch64 run took 97.6 seconds. Keep the full second-solver sweep, cold Alive2
setup and seed/profiling diagnostics on demand.
