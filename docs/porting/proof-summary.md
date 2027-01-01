# Proof map: counts

Made by `verification/proof_map.py` from [the map](proof-map.tsv); do not edit.
The script says at its start what the words mean.

There are 1657 names in the libraries of musl 1.2.6.

Only the first two columns are proofs. `By form` says that there is no loop, no circle of calls, no system call and no
function of the program; it is about termination only.

`U8` marks reachable emitted indirect calls. Program-supplied callbacks (for example cookie readers,
exit and atfork hooks, comparators, or signal handlers) can call any C function. What those functions do,
and any additional premises they need, are not counted here. An indirect marker does not identify its target.

| target | question | proven by Verus | checked completely by Kani | by form | checked within limits by Kani | partly | not proven | not applicable |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| aarch64 | safety | 301 | 0 | 0 | 0 | 1268 | 52 | 36 |
| aarch64 | result | 82 | 265 | 0 | 66 | 1147 | 61 | 36 |
| aarch64 | termination | 256 | 0 | 337 | 0 | 1003 | 8 | 53 |
| x86_64 | safety | 298 | 0 | 0 | 0 | 1278 | 48 | 33 |
| x86_64 | result | 82 | 0 | 0 | 0 | 1480 | 62 | 33 |
| x86_64 | termination | 256 | 0 | 321 | 0 | 1001 | 29 | 50 |

## What is missing alone

Functions whose safety lacks one thing only. An entry that is moved into `verus!` still needs its own proof.

| target | only its entry inside `verus!` | only other ordinary Rust inside `verus!` | only a named assumption for trusted places | only assembly |
| --- | ---: | ---: | ---: | ---: |
| aarch64 | 15 | 2 | 12 | 6 |
| x86_64 | 12 | 2 | 54 | 37 |
