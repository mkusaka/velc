# 0023: Drop scan variants that cost time

**2026-12-30 · Adopted with refused trials**

**Context.** The scanf family pulled in large numeric conversion paths.
The x86-64 link included multiple instantiations of the binary80 reader;
AArch64 uses a different long-double representation.

**Tried and found.** A shared binary80 reader and limb operations reduced
x86-64 linked size. In the same slice, a keyword loop and an early compressed
power-table variant were tested together; Arm short/long `strtod` took
1.0348×/1.0759× the baseline median. Reverting that pair restored the Arm
objects. Later variants were measured separately; the result does not
identify which dropped change caused how much loss.

**Good.** Retains the measured x86-64 size reduction without giving Arm
credit for it. The window scanner remains a distinct earlier improvement.

**Bad.** The first combined size trial cost native speed; smaller objects
alone say nothing about conversion throughput. End-to-end result and
termination remain separate from the checked limb steps.

**Decision.** Keep the shared x86-64 reductions and revert the keyword and
first outer-power compression edits in this trial. Qualify any new Arm
conversion change separately.

**Revisit if** paired short, long and wide-field tests show a size gain with
no reproducible slowdown and preserve flags, errno and end pointers.

**Evidence.** [Scanner scope](../../crates/velc-scan/README.md), commits
`adb81829`, `3d3698d8`, [slow Arm pair 52755673547](https://github.com/mkusaka/velc/actions/runs/52755673547),
[restored Arm pair 52757629413](https://github.com/mkusaka/velc/actions/runs/52757629413).
