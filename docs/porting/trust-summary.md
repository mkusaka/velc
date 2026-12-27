# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 276 | 68 | 281 |
| external-body | 390 | 17 | 9 | 407 | 399 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 87 | 0 | 0 | 87 | 87 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 40 | 0 | 0 | 40 | 40 |
| tracked-assume-new | 193 | 0 | 1 | 193 | 194 |
| unchecked-attribute | 86 | 0 | 0 | 86 | 86 |
| unsafe-block | 2899 | 197 | 311 | 3096 | 3210 |
| unsafe-extern | 182 | 11 | 8 | 193 | 190 |
| unsafe-fn | 1476 | 109 | 71 | 1585 | 1547 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 5509 | 421 | 747 | 5930 | 6256 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2899 | 197 | 311 | 3096 | 3210 |
| unsafe-extern | 182 | 11 | 8 | 193 | 190 |
| unsafe-fn | 1476 | 109 | 71 | 1585 | 1547 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 4564 | 317 | 390 | 4881 | 4954 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 318 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 0 | 13 | 223 | 610 |
| partly | 0 | 2 | 0 | 0 | 9 | 0 | 0 | 2 | 0 | 0 | 0 | 182 | 43 | 238 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 0 | 18 | 78 | 0 | 4 | 2 | 2 | 0 | 211 | 66 | 387 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 69 | 442 | 37 | 12 | 90 | 76 | 2 | 2027 | 960 | 3726 |
| **all** | 332 | 37 | 1 | 1 | 115 | 526 | 37 | 19 | 92 | 78 | 2 | 2435 | 1292 | 4967 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 597 | 6 | 0 | 44 | 0 | 323 | 970 |
| other | 0 | 0 | 4 | 70 | 0 | 435 | 509 |
| boundary | 13 | 189 | 2 | 207 | 0 | 1970 | 2381 |
| unknown | 0 | 43 | 0 | 66 | 0 | 998 | 1107 |

Provable with Verus and not proven: 373.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 266 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 0 | 13 | 223 | 558 |
| partly | 0 | 2 | 0 | 0 | 9 | 0 | 0 | 2 | 0 | 0 | 0 | 195 | 43 | 251 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 0 | 18 | 78 | 0 | 4 | 2 | 2 | 0 | 197 | 66 | 373 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 70 | 459 | 37 | 12 | 91 | 76 | 2 | 2163 | 940 | 3862 |
| **all** | 281 | 37 | 1 | 1 | 116 | 543 | 37 | 19 | 93 | 78 | 2 | 2570 | 1272 | 5050 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 545 | 6 | 0 | 44 | 0 | 324 | 919 |
| other | 0 | 0 | 4 | 70 | 0 | 450 | 524 |
| boundary | 13 | 202 | 2 | 193 | 0 | 2109 | 2519 |
| unknown | 0 | 43 | 0 | 66 | 0 | 979 | 1088 |

Provable with Verus and not proven: 374.

## Quality of the ledger

Classes of shipped unsafe code: 3178 by machine (1310 of them unknown), 2137 by reading, 46 after an attempted proof.

No safety condition is written: unsafe-block 1229, unsafe-extern 199, unsafe-fn 419, unsafe-impl 4.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3415, unsafe-extern 201, unsafe-fn 1656, unsafe-impl 7; 6898 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
