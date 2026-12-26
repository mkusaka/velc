# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 3 | 64 | 278 | 67 | 281 |
| external-body | 177 | 45 | 13 | 222 | 190 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 94 | 7 | 0 | 101 | 94 |
| global-asm | 123 | 32 | 71 | 155 | 194 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 15 | 1 | 0 | 16 | 15 |
| tracked-assume-new | 40 | 14 | 0 | 54 | 40 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 3096 | 398 | 688 | 3494 | 3784 |
| unsafe-extern | 170 | 19 | 14 | 189 | 184 |
| unsafe-fn | 1333 | 229 | 161 | 1562 | 1494 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 5176 | 810 | 1225 | 5986 | 6401 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3096 | 398 | 688 | 3494 | 3784 |
| unsafe-extern | 170 | 19 | 14 | 189 | 184 |
| unsafe-fn | 1333 | 229 | 161 | 1562 | 1494 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 4608 | 646 | 863 | 5254 | 5471 |

Not in a shipped object: ghost, external-body: 3; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 0 | 34 | 0 | 0 | 0 | 5 | 5 | 0 | 1 | 0 | 0 | 4 | 554 | 603 |
| partly | 0 | 1 | 0 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 122 | 131 | 262 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 0 | 3 | 0 | 0 | 0 | 24 | 30 | 0 | 0 | 2 | 0 | 50 | 178 | 287 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 4 | 1 | 1 | 1 | 97 | 391 | 3 | 3 | 58 | 2 | 1474 | 2050 | 4095 |
| **all** | 10 | 45 | 1 | 1 | 1 | 133 | 427 | 3 | 6 | 60 | 2 | 1652 | 2913 | 5254 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 599 | 2 | 0 | 36 | 0 | 433 | 1070 |
| other | 0 | 0 | 5 | 23 | 0 | 295 | 323 |
| boundary | 4 | 129 | 2 | 50 | 0 | 1256 | 1441 |
| unknown | 0 | 131 | 0 | 178 | 0 | 2111 | 2420 |

Provable with Verus and not proven: 471.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 0 | 34 | 0 | 0 | 0 | 5 | 5 | 0 | 1 | 0 | 0 | 4 | 676 | 725 |
| partly | 0 | 1 | 0 | 0 | 0 | 6 | 31 | 0 | 2 | 0 | 0 | 94 | 131 | 265 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 0 | 1 | 0 | 0 | 0 | 23 | 26 | 0 | 0 | 2 | 0 | 44 | 152 | 248 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 14 | 12 | 1 | 1 | 1 | 100 | 495 | 3 | 4 | 69 | 2 | 1562 | 1962 | 4226 |
| **all** | 14 | 51 | 1 | 1 | 1 | 135 | 558 | 3 | 7 | 71 | 2 | 1706 | 2921 | 5471 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 721 | 33 | 0 | 32 | 0 | 490 | 1276 |
| other | 0 | 0 | 5 | 20 | 0 | 367 | 392 |
| boundary | 4 | 101 | 2 | 44 | 0 | 1351 | 1502 |
| unknown | 0 | 131 | 0 | 152 | 0 | 2018 | 2301 |

Provable with Verus and not proven: 555.

## Quality of the ledger

Classes of shipped unsafe code: 5324 by machine (3184 of them unknown), 733 by reading, 60 after an attempted proof.

No safety condition is written: unsafe-block 1983, unsafe-extern 201, unsafe-fn 570, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1572, function type 58, unsafe-block 4191, unsafe-extern 203, unsafe-fn 1724, unsafe-impl 9; 7757 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
