# 0020: Do not switch the release to size flags

**2026-12-30 · Trial not adopted**

**Context.** Linked programs remained large after fine-grained archive cuts.
Changing code generation might recover more bytes than moving units.

**Tried and found.** On five matched static links, PIC `-Copt-level=z`
and `-Cforce-unwind-tables=no` except for core and multibyte saved 38,120
summed text/data bytes on x86-64 and 24,784 on AArch64. Unwind flags had
no effect by themselves on those Arm links. A fully static x86 relocation
trial failed the archive cutter; `--gc-sections` gave smaller gains and also
shrunk musl. The size trials did not measure throughput or reverify the final
release profile.

**Good.** A smaller optional profile looks plausible, particularly for
output-heavy links. The dominant settings differ by architecture.

**Bad.** Settings interact; the combined savings are not additive.
Compilation, verification, ABI and speed results for these trials are
incomplete, and the flags must match across imported crates.

**Decision.** Keep the shipped optimization settings. Retain the trial;
consider a separate size profile, not an unmeasured default switch.

**Revisit if** both profiles pass the full proof, archive and ABI comparisons
and matched timing does not lose established wins.

**Evidence.** [Current flags](../../tools/crates.py), [size fixtures](../../tests/archive/size.py),
[combined x86-64 trial 52591165225](https://github.com/mkusaka/velc/actions/runs/52591165225),
[combined Arm trial 52591848030](https://github.com/mkusaka/velc/actions/runs/52591848030).
