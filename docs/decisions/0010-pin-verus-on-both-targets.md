# 0010: Pin Verus on both targets

**2026-12-30 · Adopted**

**Context.** A verifier upgrade can alter proof acceptance, emitted objects
and diagnostics. The two targets need comparable evidence, not necessarily
comparable run times.

**Tried and found.** The update to `0.2026.12.27.fb52791` first rejected two
assembly declarations before proof. A repaired update passed on both targets
and matched the old object hashes on each. A new-checks trial changed code
generation until adjusted; keep feature trials separate from the version
switch. In the update study elapsed time improved on x86-64 and rose on
AArch64; neither is a general solver-performance claim.

**Good.** Official, digest-checked Linux releases can use one verifier pin;
its source and documentation define which proof idioms are supported.

**Bad.** Capability changes can block assembly or a proof, and a suite can
silently pick the wrong Rust toolchain if it relies on the host default.

**Decision.** Pin the official release and matching toolchains, verify both
targets and their objects, and rerun mutant and other negative controls. Keep
necessary syntax repairs distinct from optional proof or behavior changes.

**Revisit if** a new release closes a real proof gap or fixes a defect, after
both targets and the controls qualify it again.

**Evidence.** Commit `dcae0607`, [x86 bootstrap](../../tools/bootstrap.sh),
[AArch64 installer](../../tools/aarch64/verus.sh), early failure
[52593918226](https://github.com/mkusaka/velc/actions/runs/52593918226),
object comparisons [52612270951](https://github.com/mkusaka/velc/actions/runs/52612270951)
and [52612265986](https://github.com/mkusaka/velc/actions/runs/52612265986).
