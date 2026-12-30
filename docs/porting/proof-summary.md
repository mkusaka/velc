# Proof map: counts

Made by `verification/proof_map.py` from [the map](proof-map.tsv); do not edit.
The script says at its start what the words mean.

There are 1657 names in the libraries of musl 1.2.6.

Only the first two columns are proofs. `By form` says that there is no loop, no circle of calls, no system call and no
function of the program; it is about termination only.

| target | question | proven by Verus | checked completely by Kani | by form | checked within limits by Kani | partly | not proven | not applicable |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| aarch64 | safety | 117 | 0 | 0 | 0 | 1411 | 93 | 36 |
| aarch64 | result | 43 | 265 | 0 | 90 | 1147 | 76 | 36 |
| aarch64 | termination | 115 | 0 | 442 | 0 | 1039 | 8 | 53 |
| x86_64 | safety | 118 | 0 | 0 | 0 | 1419 | 87 | 33 |
| x86_64 | result | 43 | 0 | 0 | 0 | 1507 | 74 | 33 |
| x86_64 | termination | 115 | 0 | 437 | 0 | 1026 | 29 | 50 |

## What is missing alone

Functions whose safety lacks one thing only. An entry that is moved into `verus!` still needs its own proof.

| target | only its entry inside `verus!` | only other ordinary Rust inside `verus!` | only a named assumption for trusted places | only assembly |
| --- | ---: | ---: | ---: | ---: |
| aarch64 | 125 | 2 | 11 | 7 |
| x86_64 | 121 | 1 | 42 | 38 |
