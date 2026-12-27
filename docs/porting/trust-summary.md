# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 277 | 68 | 282 |
| external-body | 300 | 12 | 10 | 312 | 310 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 86 | 0 | 0 | 86 | 86 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 27 | 0 | 0 | 27 | 27 |
| tracked-assume-new | 160 | 0 | 1 | 160 | 161 |
| unchecked-attribute | 86 | 0 | 0 | 86 | 86 |
| unsafe-block | 3038 | 211 | 315 | 3249 | 3353 |
| unsafe-extern | 178 | 11 | 8 | 189 | 186 |
| unsafe-fn | 1470 | 108 | 70 | 1578 | 1540 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5504 | 429 | 752 | 5933 | 6256 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3038 | 211 | 315 | 3249 | 3353 |
| unsafe-extern | 178 | 11 | 8 | 189 | 186 |
| unsafe-fn | 1470 | 108 | 70 | 1578 | 1540 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4696 | 330 | 393 | 5026 | 5089 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 318 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 13 | 198 | 585 |
| partly | 0 | 2 | 0 | 0 | 9 | 0 | 0 | 2 | 0 | 0 | 161 | 43 | 217 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 1 | 0 | 0 | 18 | 59 | 0 | 4 | 2 | 2 | 187 | 68 | 345 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 8 | 0 | 1 | 1 | 37 | 380 | 37 | 12 | 89 | 74 | 1815 | 1419 | 3873 |
| **all** | 330 | 37 | 1 | 1 | 83 | 445 | 37 | 19 | 91 | 76 | 2178 | 1728 | 5026 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 572 | 6 | 0 | 44 | 0 | 315 | 937 |
| other | 0 | 0 | 4 | 50 | 0 | 355 | 409 |
| boundary | 13 | 168 | 2 | 183 | 0 | 1743 | 2109 |
| unknown | 0 | 43 | 0 | 68 | 0 | 1460 | 1571 |

Provable with Verus and not proven: 365.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 266 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 13 | 199 | 534 |
| partly | 0 | 2 | 0 | 0 | 9 | 0 | 0 | 2 | 0 | 0 | 175 | 43 | 231 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 1 | 0 | 0 | 18 | 59 | 0 | 4 | 2 | 2 | 174 | 68 | 332 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 38 | 396 | 37 | 13 | 90 | 74 | 1930 | 1396 | 3986 |
| **all** | 280 | 37 | 1 | 1 | 84 | 461 | 37 | 20 | 92 | 76 | 2294 | 1706 | 5089 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 521 | 6 | 0 | 44 | 0 | 324 | 895 |
| other | 0 | 0 | 4 | 50 | 0 | 363 | 417 |
| boundary | 13 | 182 | 2 | 170 | 0 | 1861 | 2228 |
| unknown | 0 | 43 | 0 | 68 | 0 | 1438 | 1549 |

Provable with Verus and not proven: 374.

## Quality of the ledger

Classes of shipped unsafe code: 3744 by machine (1786 of them unknown), 1629 by reading, 46 after an attempted proof.

No safety condition is written: unsafe-block 1474, unsafe-extern 195, unsafe-fn 470, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3572, unsafe-extern 197, unsafe-fn 1648, unsafe-impl 10; 7046 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
