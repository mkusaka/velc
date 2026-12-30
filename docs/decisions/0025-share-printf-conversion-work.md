# 0025: Share printf work, not every fast-path variant

**2026-12-31 · Adopted with unselected trials**

**Context.** A linked `fprintf` included repeated integer and digit logic,
with large output code on both targets. An output-preserving rewrite also
has to preserve stream callback boundaries, counts and errors.

**Tried and found.** Compare shared piece emission, one integer loop,
preflight of bare directives, direct emission of decimal limb groups and
variants of inlining and literal precision handling. A tiny cold split
variant made sampled integer `fprintf` about 5.8% slower than the x86-64
baseline in one paired run. It was not retained as tested; the final
selection rationale for each variant was not recorded. The retained slice
reduced linked `fprintf` text+data by 12,464 bytes on x86-64 and 10,708 on
AArch64 in the matched fixture; both links still exceeded musl.

**Good.** Reduce duplication without specializing a runtime format into a
fixture-only path. Compare stream and memory sinks separately.

**Bad.** A small parser or inlining change can cost time on one target.
A successful output count proof does not establish all bytes or callbacks.

**Decision.** Share the conversion work and retain the checked layout of
the measured slice, not the entire exploratory set. Keep byte, count, flag
and stream-piece tests separate.

**Revisit if** a smaller variant survives paired timing, cookie traces and
floating-point controls on both targets.

**Evidence.** Commits `4b569816`, `9d0bcf09`, `26b8a6f8`,
[trial 52767777408](https://github.com/mkusaka/velc/actions/runs/52767777408),
[linked sizes 52758892365](https://github.com/mkusaka/velc/actions/runs/52758892365),
[paired checks 52778524367](https://github.com/mkusaka/velc/actions/runs/52778524367).
