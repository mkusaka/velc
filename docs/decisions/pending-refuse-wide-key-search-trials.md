# Pending: Refuse the wide key-search trials

**2027-01-02 · Refused**

Keep the current `wcschr` and `wcsrchr` routes. A proof of the replacement is not enough when the emitted code loses the short scans.

- [53297565112](https://github.com/mkusaka/velc/actions/runs/53297565112) and [53299779118](https://github.com/mkusaka/velc/actions/runs/53299779118): the first trial also changed `wcsstr` and failed Arm formatting; the direct byte-address retry still changed the substring code and failed the pointer-equality assertion on both CPUs.
- [53302721561](https://github.com/mkusaka/velc/actions/runs/53302721561): both Verus jobs, both wrong-entry controls, 1,188 pinned-musl guarded cases and Arm audit passed. Only `wcschr` and `wcsrchr` changed. Arm code grew 64→76 and 72→76 bytes; matched medians were 19–24% slower for first-word `wcschr` hits and 17–26% slower for eight-word `wcsrchr` scans.
- [53305472832](https://github.com/mkusaka/velc/actions/runs/53305472832): the cursor retry failed its address assertion on both CPUs, so no Arm speed claim is possible. The x86-64 eight-word `wcsrchr` cases were 17–39% slower despite reducing the entry from 58 to 41 bytes; identical-binary controls stayed within 0.5%.

All timings compare the candidate and baseline within the same native run. Do not repeat these routes without an explanation and a measured alternative. Leave the existing result and termination verdicts unchanged; in particular the O2 pointer operation is not a Verus termination proof.
