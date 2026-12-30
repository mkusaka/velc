# Proof map: counts

Made by `verification/proof_map.py` from [the map](proof-map.tsv); do not edit.
The script says at its start what the words mean.

There are 1657 names in the libraries of musl 1.2.6.

Only the first two columns are proofs. `By form` says that there is no loop, no circle of calls, no system call and no
function of the program; it is about termination only.

| target | question | proven by Verus | checked completely by Kani | by form | checked within limits by Kani | partly | not proven | not applicable |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| aarch64 | safety | 203 | 0 | 0 | 0 | 1352 | 66 | 36 |
| aarch64 | result | 43 | 265 | 0 | 90 | 1151 | 72 | 36 |
| aarch64 | termination | 195 | 0 | 372 | 0 | 1029 | 8 | 53 |
| x86_64 | safety | 205 | 0 | 0 | 0 | 1360 | 59 | 33 |
| x86_64 | result | 43 | 0 | 0 | 0 | 1512 | 69 | 33 |
| x86_64 | termination | 195 | 0 | 366 | 0 | 1017 | 29 | 50 |

## What is missing alone

Functions whose safety lacks one thing only. An entry that is moved into `verus!` still needs its own proof.

| target | only its entry inside `verus!` | only other ordinary Rust inside `verus!` | only a named assumption for trusted places | only assembly |
| --- | ---: | ---: | ---: | ---: |
| aarch64 | 51 | 4 | 15 | 6 |
| x86_64 | 45 | 2 | 56 | 37 |
