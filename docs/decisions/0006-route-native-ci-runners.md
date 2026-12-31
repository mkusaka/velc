# 0006: Route native CI runners

**2026-12-30 · Adopted**

**Context.** Both targets need native tests. Shared hosted queues delayed
independent jobs, and a runner change can invalidate a timing comparison.

**Tried and found.** Native GitHub jobs used the default images. Work and
integration workflows added runner selection through repository variables,
with GitHub-hosted defaults. A work-run attempt on another image did not
reach its tests because a required sysctl was absent; preparation now
checks the optional setting before writing it.

**Good.** Native capacity can be changed without a source patch; PR jobs in
the full workflow retain the GitHub default. Queue time can be separated
from test duration.

**Bad.** Images and processors are not interchangeable for timings or
kernel fixtures. Tool caches may be cold on a different runner.

**Decision.** Use supported native GitHub or Ubicloud runners and keep the
standard fallback. Do not credit a setup failure as a test result or compare
speeds across runner classes.

**Revisit if** a runner fails the setup or cannot reproduce the workload and
controls. Compare queue, job time and test results separately.

**Evidence.** [Full workflow](../../.github/workflows/ci.yml),
[work workflow](../../.github/workflows/work.yml), commits `9832dd98`,
`30b7bd84`; setup failure [52590660054](https://github.com/mkusaka/velc/actions/runs/52590660054).
