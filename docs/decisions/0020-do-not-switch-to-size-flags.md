# 0020: Do not switch the release to size flags

**2026-12-30 · Trial not adopted**

**Context.** Linked programs remained large after fine-grained archive cuts.
Changing code generation might recover more bytes than moving units.

**Tried and found.** On five matched static links, PIC `-Copt-level=z`
and `-Cforce-unwind-tables=no` except for core and multibyte saved 38,120
summed text/data bytes on x86-64 and 24,784 on AArch64. Unwind flags had
no effect by themselves on those Arm links. A fully static x86 relocation
trial failed the archive cutter; `--gc-sections` gave smaller gains and also
shrunk musl. No throughput or release-profile reverification was measured.

Linked text+data bytes, O3 PIC → size variant:

| Fixture | x86-64 | AArch64 |
|---|---:|---:|
| empty | 4,618 → 3,411 | 4,332 → 3,962 |
| mutex | 9,570 → 7,491 | 9,428 → 7,918 |
| output | 60,922 → 41,688 | 53,556 → 40,185 |
| thread | 17,064 → 10,871 | 28,244 → 25,044 |
| three | 30,004 → 20,597 | 41,216 → 34,883 |

**Good.** A smaller optional profile looks plausible, particularly for
output-heavy links. The dominant settings differ by architecture.

**Bad.** Settings interact; the combined savings are not additive. A trial
that rebuilt stdio separately on Arm lost its `VaList` callees. A size-only
experiment cannot qualify a release build.

**Decision.** Keep the shipped optimization settings. Retain the trial;
consider a separate size profile, not an unmeasured default switch.

**Revisit if** both profiles pass the full proof, archive and ABI comparisons
and matched timing does not lose established wins.

**Evidence.** [Current flags](../../tools/crates.py), [size fixtures](../../tests/archive/size.py),
[combined x86-64 trial 52591165225](https://github.com/mkusaka/velc/actions/runs/52591165225),
[combined Arm trial 52591848030](https://github.com/mkusaka/velc/actions/runs/52591848030).
