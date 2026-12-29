# Proof map: counts

Made by `verification/proof_map.py` from [the map](proof-map.tsv); do not edit.
The script says at its start what the words mean.

There are 1657 names in the libraries of musl 1.2.6.

Only the first two columns are proofs. `By form` says that there is no loop, no circle of calls, no system call and no
function of the program; it is about termination only.

| target | question | proven by Verus | checked completely by Kani | by form | checked within limits by Kani | partly | not proven | not applicable |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| aarch64 | safety | 116 | 0 | 0 | 0 | 1412 | 93 | 36 |
| aarch64 | result | 76 | 261 | 0 | 90 | 1118 | 76 | 36 |
| aarch64 | termination | 114 | 0 | 405 | 0 | 1077 | 8 | 53 |
| x86_64 | safety | 117 | 0 | 0 | 0 | 1420 | 87 | 33 |
| x86_64 | result | 76 | 0 | 0 | 0 | 1474 | 74 | 33 |
| x86_64 | termination | 114 | 0 | 376 | 0 | 1088 | 29 | 50 |

## What is missing alone

Functions whose safety lacks one thing only. An entry that is moved into `verus!` still needs its own proof.

| target | only its entry inside `verus!` | only other ordinary Rust inside `verus!` | only a named assumption for trusted places | only assembly |
| --- | ---: | ---: | ---: | ---: |
| aarch64 | 121 | 2 | 11 | 7 |
| x86_64 | 119 | 1 | 41 | 38 |
