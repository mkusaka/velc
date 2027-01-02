# 0303: Run the bounded checks in parts

**2027-01-03 · Adopted**

## Decision

The two bounded jobs of ci.yml are a matrix: three parts on AArch64 and two on
x86-64. `BOUNDED_PART=K/N` takes every Nth harness of the default selection,
from the Kth, with its wrong versions. Named and `--long` runs, and work.yml,
are not divided. Before any harness runs, bounded.py reads the part lists of
ci.yml and fails unless they run each harness and wrong version exactly once.
The `passed` job needs both matrices, so it needs every part.

`termios::pty_name_r` is started first in its part and is solved with Kissat.
Its harness, domain and assertions are unchanged, and its two wrong versions are
still refused on both targets.

## Why

Solving dominates: on x86-64 the logs of one run have 83 minutes of solver time
and 14 minutes of Cargo builds, some of them waiting for the shared target.
Splitting is what helps. One harness is too long for any division with CaDiCaL:
29 minutes on AArch64, nearly all of it in one call over the digit divisions.
Run 53309665537 divided the jobs with CaDiCaL: the AArch64 part with this
harness still took 29.5 minutes. Kani bundles Kissat. Its answer
was already trusted for two `quad` harnesses on AArch64; on x86-64 it is new.

## Results

ci.yml jobs, minutes, on four-core machines:

| Target | Before, one job | After, each part |
|---|---|---|
| AArch64 | 50.5 | 18.2, 20.9, 17.7 |
| x86-64 | 24.6 | 16.2, 12.7 |

Before is run 53301808265 and after is run 53323340828. The later run had only
the `tested`, bounded and `passed` jobs of ci.yml, in a temporary commit. Its
parts ran 194 harnesses and 217 wrong versions on AArch64 and 169 and 243 on
x86-64, with no failure. Queueing for machines is not in these times.

With Kissat `pty_name_r` took 19.5 minutes on AArch64 and, on x86-64, 13.5 of
solving instead of 15. MiniSat had not finished after an hour on a two-core
AArch64 machine and was stopped.

## Limits

The cost is more machines per run. The times are of a job, not of a run: in run
53323340828 the AArch64 parts waited for machines and started at 16:18, 16:25
and 16:42, so the last ended 42 minutes after the first began. Without free
machines the division gains little; fewer parts would then be better.

The parts are balanced by count, not by time. The `TIME` lines of the logs give
each check's duration; use them if a part grows past the others.
`pty_name_r` alone holds its AArch64 part near 20 minutes.
