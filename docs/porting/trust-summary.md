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

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 409 | 32 | 0 | 0 | 18 | 14 | 0 | 6 | 0 | 0 | 195 | 56 | 730 |
| partly | 5 | 2 | 0 | 0 | 9 | 6 | 0 | 17 | 0 | 0 | 78 | 8 | 125 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 0 | 24 | 88 | 0 | 4 | 3 | 2 | 265 | 10 | 402 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 27 | 389 | 37 | 12 | 88 | 78 | 2023 | 953 | 3618 |
| **all** | 428 | 37 | 1 | 1 | 79 | 498 | 37 | 39 | 91 | 80 | 2563 | 1027 | 4881 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 530 | 13 | 0 | 47 | 0 | 265 | 855 |
| other | 0 | 4 | 4 | 78 | 0 | 410 | 496 |
| boundary | 200 | 100 | 2 | 267 | 0 | 1954 | 2523 |
| unknown | 0 | 8 | 0 | 10 | 0 | 989 | 1007 |

Provable with Verus and not proven: 325.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 357 | 32 | 0 | 0 | 18 | 14 | 0 | 6 | 0 | 0 | 195 | 55 | 677 |
| partly | 5 | 2 | 0 | 0 | 9 | 7 | 0 | 17 | 0 | 0 | 80 | 8 | 128 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 0 | 24 | 88 | 0 | 4 | 3 | 2 | 252 | 8 | 387 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 28 | 415 | 37 | 12 | 88 | 78 | 2152 | 934 | 3756 |
| **all** | 377 | 37 | 1 | 1 | 80 | 525 | 37 | 39 | 91 | 80 | 2681 | 1005 | 4954 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 477 | 13 | 0 | 47 | 0 | 266 | 803 |
| other | 0 | 5 | 4 | 78 | 0 | 434 | 521 |
| boundary | 200 | 102 | 2 | 254 | 0 | 2086 | 2644 |
| unknown | 0 | 8 | 0 | 8 | 0 | 970 | 986 |

Provable with Verus and not proven: 326.

## Quality of the ledger

Classes of shipped unsafe code: 2852 by machine (1048 of them unknown), 2369 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1229, unsafe-extern 199, unsafe-fn 419, unsafe-impl 4.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3415, unsafe-extern 201, unsafe-fn 1656, unsafe-impl 7; 6898 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
