# Proof map: counts

Made by `verification/proof_map.py` from [the map](proof-map.tsv); do not edit.
The script says at its start what the words mean.

There are 1657 names in the libraries of musl 1.2.6.

Only the first two columns are proofs. `By form` says that there is no loop, no circle of calls, no system call and no
function of the program; it is about termination only.

| target | question | proven by Verus | checked completely by Kani | by form | checked within limits by Kani | partly | not proven | not applicable |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| aarch64 | safety | 144 | 0 | 0 | 0 | 1389 | 88 | 36 |
| aarch64 | result | 99 | 247 | 0 | 90 | 1106 | 79 | 36 |
| aarch64 | termination | 137 | 0 | 467 | 0 | 992 | 8 | 53 |
| x86_64 | safety | 144 | 0 | 0 | 0 | 1398 | 82 | 33 |
| x86_64 | result | 99 | 0 | 0 | 0 | 1448 | 77 | 33 |
| x86_64 | termination | 137 | 0 | 469 | 0 | 972 | 29 | 50 |

## What is missing alone

Functions whose safety lacks one thing only. An entry that is moved into `verus!` still needs its own proof.

| target | only its entry inside `verus!` | only other ordinary Rust inside `verus!` | only a named assumption for trusted places | only assembly |
| --- | ---: | ---: | ---: | ---: |
| aarch64 | 101 | 1 | 17 | 7 |
| x86_64 | 98 | 1 | 46 | 38 |
