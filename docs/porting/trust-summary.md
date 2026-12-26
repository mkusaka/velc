# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 3 | 64 | 278 | 67 | 281 |
| external-body | 192 | 36 | 58 | 228 | 250 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 97 | 3 | 1 | 100 | 98 |
| global-asm | 123 | 32 | 71 | 155 | 194 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 15 | 1 | 0 | 16 | 15 |
| tracked-assume-new | 47 | 6 | 9 | 53 | 56 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 3108 | 389 | 428 | 3497 | 3536 |
| unsafe-extern | 170 | 19 | 13 | 189 | 183 |
| unsafe-fn | 1346 | 215 | 81 | 1561 | 1427 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 5226 | 766 | 939 | 5992 | 6165 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3108 | 389 | 428 | 3497 | 3536 |
| unsafe-extern | 170 | 19 | 13 | 189 | 183 |
| unsafe-fn | 1346 | 215 | 81 | 1561 | 1427 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 4633 | 623 | 522 | 5256 | 5155 |

Not in a shipped object: ghost, external-body: 3; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 0 | 34 | 0 | 0 | 0 | 5 | 5 | 0 | 1 | 0 | 0 | 4 | 557 | 606 |
| partly | 0 | 1 | 0 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 122 | 131 | 262 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 0 | 3 | 0 | 0 | 0 | 26 | 31 | 0 | 0 | 2 | 0 | 50 | 178 | 290 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 4 | 1 | 1 | 1 | 97 | 390 | 3 | 3 | 58 | 2 | 1474 | 2047 | 4091 |
| **all** | 10 | 45 | 1 | 1 | 1 | 135 | 427 | 3 | 6 | 60 | 2 | 1652 | 2913 | 5256 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 602 | 2 | 0 | 39 | 0 | 431 | 1074 |
| other | 0 | 0 | 5 | 23 | 0 | 295 | 323 |
| boundary | 4 | 129 | 2 | 50 | 0 | 1256 | 1441 |
| unknown | 0 | 131 | 0 | 178 | 0 | 2109 | 2418 |

Provable with Verus and not proven: 472.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 55 | 34 | 0 | 0 | 0 | 9 | 5 | 0 | 1 | 0 | 0 | 4 | 498 | 606 |
| partly | 5 | 1 | 0 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 109 | 131 | 254 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 0 | 3 | 0 | 0 | 0 | 41 | 33 | 0 | 0 | 18 | 0 | 51 | 152 | 298 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 11 | 4 | 1 | 1 | 1 | 94 | 320 | 3 | 2 | 39 | 2 | 1553 | 1959 | 3990 |
| **all** | 71 | 45 | 1 | 1 | 1 | 151 | 359 | 3 | 5 | 57 | 2 | 1719 | 2740 | 5155 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 602 | 7 | 0 | 56 | 0 | 412 | 1077 |
| other | 0 | 0 | 5 | 39 | 0 | 215 | 259 |
| boundary | 4 | 116 | 2 | 51 | 0 | 1345 | 1518 |
| unknown | 0 | 131 | 0 | 152 | 0 | 2018 | 2301 |

Provable with Verus and not proven: 475.

## Quality of the ledger

Classes of shipped unsafe code: 5120 by machine (3002 of them unknown), 598 by reading, 60 after an attempted proof.

No safety condition is written: unsafe-block 1747, unsafe-extern 200, unsafe-fn 522, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1572, function type 58, unsafe-block 3933, unsafe-extern 202, unsafe-fn 1642, unsafe-impl 9; 7416 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
