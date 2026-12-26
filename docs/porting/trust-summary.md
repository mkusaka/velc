# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 4 | 64 | 278 | 68 | 282 |
| external-body | 290 | 36 | 58 | 326 | 348 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 76 | 1 | 1 | 77 | 77 |
| global-asm | 123 | 32 | 71 | 155 | 194 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 25 | 1 | 0 | 26 | 25 |
| tracked-assume-new | 58 | 6 | 9 | 64 | 67 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 2989 | 389 | 428 | 3378 | 3417 |
| unsafe-extern | 171 | 19 | 13 | 190 | 184 |
| unsafe-fn | 1372 | 215 | 81 | 1587 | 1453 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5234 | 764 | 939 | 5998 | 6173 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2989 | 389 | 428 | 3378 | 3417 |
| unsafe-extern | 171 | 19 | 13 | 190 | 184 |
| unsafe-fn | 1372 | 215 | 81 | 1587 | 1453 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4542 | 623 | 522 | 5165 | 5064 |

Not in a shipped object: ghost, external-body: 4; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 5 | 34 | 0 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 16 | 519 | 598 |
| partly | 0 | 1 | 0 | 0 | 0 | 9 | 0 | 0 | 2 | 0 | 0 | 170 | 131 | 313 |
| model only | 0 | 2 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 7 | 0 | 0 | 0 | 24 | 53 | 0 | 0 | 2 | 2 | 123 | 161 | 377 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 8 | 0 | 1 | 1 | 1 | 44 | 354 | 3 | 3 | 58 | 4 | 1655 | 1739 | 3871 |
| **all** | 18 | 44 | 1 | 1 | 1 | 96 | 413 | 3 | 6 | 60 | 6 | 1966 | 2550 | 5165 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 582 | 5 | 0 | 86 | 0 | 334 | 1007 |
| other | 0 | 0 | 4 | 24 | 0 | 299 | 327 |
| boundary | 16 | 177 | 2 | 106 | 0 | 1446 | 1747 |
| unknown | 0 | 131 | 0 | 161 | 0 | 1792 | 2084 |

Provable with Verus and not proven: 425.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 60 | 34 | 0 | 0 | 0 | 22 | 5 | 0 | 1 | 0 | 0 | 16 | 460 | 598 |
| partly | 5 | 1 | 0 | 0 | 0 | 9 | 0 | 0 | 2 | 0 | 0 | 157 | 131 | 305 |
| model only | 0 | 2 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 7 | 0 | 0 | 0 | 39 | 55 | 0 | 0 | 18 | 2 | 124 | 135 | 385 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 1 | 41 | 284 | 3 | 2 | 39 | 4 | 1734 | 1651 | 3770 |
| **all** | 79 | 44 | 1 | 1 | 1 | 112 | 345 | 3 | 5 | 57 | 6 | 2033 | 2377 | 5064 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 582 | 10 | 0 | 103 | 0 | 315 | 1010 |
| other | 0 | 0 | 4 | 40 | 0 | 219 | 263 |
| boundary | 16 | 164 | 2 | 107 | 0 | 1535 | 1824 |
| unknown | 0 | 131 | 0 | 135 | 0 | 1701 | 1967 |

Provable with Verus and not proven: 428.

## Quality of the ledger

Classes of shipped unsafe code: 4685 by machine (2639 of them unknown), 953 by reading, 49 after an attempted proof.

No safety condition is written: unsafe-block 1602, unsafe-extern 201, unsafe-fn 513, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1573, function type 60, unsafe-block 3814, unsafe-extern 203, unsafe-fn 1668, unsafe-impl 10; 7328 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
