# Proof map: counts

Made by `verification/proof_map.py` from [the map](proof-map.tsv); do not edit.
The script says at its start what the words mean.

There are 1657 names in the libraries of musl 1.2.6.

Only the first three columns are proofs. The emitted-byte result and termination checks run in the assembly gate.
`By form` says that there is no loop, no circle of calls, no system call and no
function of the program; it is about termination only.

`U8` marks reachable emitted indirect calls. Program-supplied callbacks (for example cookie readers,
exit and atfork hooks, comparators, or signal handlers) can call any C function. What those functions do,
and any additional premises they need, are not counted here. An indirect marker does not identify its target.

| target | question | proven by Verus | proven on emitted bytes | checked completely by Kani | by form | checked within limits by Kani | partly | not proven | not applicable |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| aarch64 | safety | 385 | 0 | 0 | 0 | 0 | 1192 | 44 | 36 |
| aarch64 | result | 263 | 5 | 282 | 0 | 75 | 957 | 39 | 36 |
| aarch64 | termination | 258 | 14 | 0 | 343 | 0 | 981 | 8 | 53 |
| x86_64 | safety | 380 | 0 | 0 | 0 | 0 | 1198 | 46 | 33 |
| x86_64 | result | 266 | 5 | 265 | 0 | 58 | 984 | 46 | 33 |
| x86_64 | termination | 258 | 5 | 0 | 328 | 0 | 987 | 29 | 50 |

## What is missing alone

Functions whose safety lacks one thing only. An entry that is moved into `verus!` still needs its own proof.

| target | only its entry inside `verus!` | only other ordinary Rust inside `verus!` | only a named assumption for trusted places | only assembly |
| --- | ---: | ---: | ---: | ---: |
| aarch64 | 21 | 2 | 10 | 6 |
| x86_64 | 29 | 2 | 18 | 37 |
