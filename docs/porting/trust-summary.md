# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 3 | 64 | 278 | 67 | 281 |
| external-body | 170 | 45 | 13 | 215 | 183 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 93 | 7 | 0 | 100 | 93 |
| global-asm | 123 | 32 | 71 | 155 | 194 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 15 | 1 | 0 | 16 | 15 |
| tracked-assume-new | 33 | 14 | 0 | 47 | 33 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 3095 | 398 | 688 | 3493 | 3783 |
| unsafe-extern | 170 | 19 | 14 | 189 | 184 |
| unsafe-fn | 1322 | 229 | 161 | 1551 | 1483 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 5149 | 810 | 1225 | 5959 | 6374 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3095 | 398 | 688 | 3493 | 3783 |
| unsafe-extern | 170 | 19 | 14 | 189 | 184 |
| unsafe-fn | 1322 | 229 | 161 | 1551 | 1483 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 4596 | 646 | 863 | 5242 | 5459 |

Not in a shipped object: ghost, external-body: 3; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 0 | 32 | 0 | 0 | 0 | 6 | 4 | 0 | 1 | 0 | 0 | 4 | 554 | 601 |
| partly | 0 | 1 | 0 | 0 | 0 | 5 | 0 | 0 | 0 | 0 | 0 | 112 | 131 | 249 |
| model only | 0 | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 0 | 3 | 0 | 0 | 0 | 26 | 25 | 0 | 0 | 2 | 0 | 42 | 178 | 276 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 4 | 1 | 1 | 1 | 102 | 400 | 3 | 5 | 58 | 2 | 1474 | 2050 | 4111 |
| **all** | 10 | 43 | 1 | 1 | 1 | 139 | 429 | 3 | 6 | 60 | 2 | 1634 | 2913 | 5242 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 597 | 1 | 0 | 38 | 0 | 451 | 1087 |
| other | 0 | 0 | 3 | 18 | 0 | 293 | 314 |
| boundary | 4 | 117 | 2 | 42 | 0 | 1256 | 1421 |
| unknown | 0 | 131 | 0 | 178 | 0 | 2111 | 2420 |

Provable with Verus and not proven: 490.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 0 | 32 | 0 | 0 | 0 | 6 | 4 | 0 | 1 | 0 | 0 | 4 | 676 | 723 |
| partly | 0 | 1 | 0 | 0 | 0 | 5 | 31 | 0 | 0 | 0 | 0 | 84 | 131 | 252 |
| model only | 0 | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 0 | 1 | 0 | 0 | 0 | 25 | 21 | 0 | 0 | 2 | 0 | 36 | 152 | 237 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 14 | 12 | 1 | 1 | 1 | 105 | 504 | 3 | 6 | 69 | 2 | 1562 | 1962 | 4242 |
| **all** | 14 | 49 | 1 | 1 | 1 | 141 | 560 | 3 | 7 | 71 | 2 | 1688 | 2921 | 5459 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 719 | 32 | 0 | 34 | 0 | 508 | 1293 |
| other | 0 | 0 | 3 | 15 | 0 | 365 | 383 |
| boundary | 4 | 89 | 2 | 36 | 0 | 1351 | 1482 |
| unknown | 0 | 131 | 0 | 152 | 0 | 2018 | 2301 |

Provable with Verus and not proven: 574.

## Quality of the ledger

Classes of shipped unsafe code: 5324 by machine (3184 of them unknown), 729 by reading, 52 after an attempted proof.

No safety condition is written: unsafe-block 1991, unsafe-extern 203, unsafe-fn 571, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1570, function type 58, unsafe-block 4190, unsafe-extern 203, unsafe-fn 1713, unsafe-impl 9; 7743 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
