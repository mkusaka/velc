# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 276 | 68 | 281 |
| external-body | 389 | 16 | 11 | 405 | 400 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 87 | 0 | 0 | 87 | 87 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 37 | 0 | 0 | 37 | 37 |
| tracked-assume-new | 170 | 0 | 1 | 170 | 171 |
| unchecked-attribute | 86 | 0 | 0 | 86 | 86 |
| unsafe-block | 3039 | 195 | 315 | 3234 | 3354 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1502 | 105 | 71 | 1607 | 1573 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 5646 | 414 | 753 | 6060 | 6399 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3039 | 195 | 315 | 3234 | 3354 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1502 | 105 | 71 | 1607 | 1573 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 4728 | 311 | 394 | 5039 | 5122 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 318 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 0 | 25 | 223 | 622 |
| partly | 0 | 2 | 0 | 0 | 9 | 1 | 0 | 2 | 0 | 0 | 0 | 264 | 43 | 321 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 0 | 18 | 90 | 0 | 4 | 2 | 2 | 0 | 220 | 66 | 408 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 38 | 436 | 37 | 12 | 90 | 76 | 2 | 2020 | 960 | 3682 |
| **all** | 332 | 37 | 1 | 1 | 84 | 533 | 37 | 19 | 92 | 78 | 2 | 2531 | 1292 | 5039 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 597 | 6 | 0 | 48 | 0 | 286 | 937 |
| other | 0 | 1 | 4 | 78 | 0 | 433 | 516 |
| boundary | 25 | 271 | 2 | 216 | 0 | 1965 | 2479 |
| unknown | 0 | 43 | 0 | 66 | 0 | 998 | 1107 |

Provable with Verus and not proven: 340.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 266 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 0 | 25 | 223 | 570 |
| partly | 0 | 2 | 0 | 0 | 9 | 1 | 0 | 2 | 0 | 0 | 0 | 277 | 43 | 334 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 0 | 18 | 90 | 0 | 4 | 2 | 2 | 0 | 206 | 66 | 394 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 39 | 453 | 37 | 12 | 91 | 76 | 2 | 2156 | 940 | 3818 |
| **all** | 281 | 37 | 1 | 1 | 85 | 550 | 37 | 19 | 93 | 78 | 2 | 2666 | 1272 | 5122 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 545 | 6 | 0 | 48 | 0 | 287 | 886 |
| other | 0 | 1 | 4 | 78 | 0 | 448 | 531 |
| boundary | 25 | 284 | 2 | 202 | 0 | 2104 | 2617 |
| unknown | 0 | 43 | 0 | 66 | 0 | 979 | 1088 |

Provable with Verus and not proven: 341.

## Quality of the ledger

Classes of shipped unsafe code: 3174 by machine (1310 of them unknown), 2213 by reading, 46 after an attempted proof.

No safety condition is written: unsafe-block 1343, unsafe-extern 197, unsafe-fn 454, unsafe-impl 4.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3557, unsafe-extern 199, unsafe-fn 1678, unsafe-impl 7; 7060 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
