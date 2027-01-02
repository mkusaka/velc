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
| aarch64 | safety | 352 | 0 | 0 | 0 | 0 | 1225 | 44 | 36 |
| aarch64 | result | 229 | 5 | 213 | 0 | 75 | 1046 | 53 | 36 |
| aarch64 | termination | 258 | 5 | 0 | 333 | 0 | 1000 | 8 | 53 |
| x86_64 | safety | 353 | 0 | 0 | 0 | 0 | 1225 | 46 | 33 |
| x86_64 | result | 233 | 5 | 197 | 0 | 57 | 1072 | 60 | 33 |
| x86_64 | termination | 258 | 5 | 0 | 318 | 0 | 997 | 29 | 50 |

## What is missing alone

Functions whose safety lacks one thing only. An entry that is moved into `verus!` still needs its own proof.

| target | only its entry inside `verus!` | only other ordinary Rust inside `verus!` | only a named assumption for trusted places | only assembly |
| --- | ---: | ---: | ---: | ---: |
| aarch64 | 19 | 15 | 10 | 6 |
| x86_64 | 29 | 11 | 18 | 37 |
