# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 3 | 64 | 278 | 67 | 281 |
| external-body | 155 | 45 | 13 | 200 | 168 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 94 | 7 | 0 | 101 | 94 |
| global-asm | 123 | 32 | 71 | 155 | 194 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 15 | 1 | 0 | 16 | 15 |
| tracked-assume-new | 29 | 14 | 0 | 43 | 29 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 3141 | 398 | 688 | 3539 | 3829 |
| unsafe-extern | 170 | 19 | 14 | 189 | 184 |
| unsafe-fn | 1334 | 229 | 161 | 1563 | 1495 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 5189 | 810 | 1225 | 5999 | 6414 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3141 | 398 | 688 | 3539 | 3829 |
| unsafe-extern | 170 | 19 | 14 | 189 | 184 |
| unsafe-fn | 1334 | 229 | 161 | 1563 | 1495 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 4654 | 646 | 863 | 5300 | 5517 |

Not in a shipped object: ghost, external-body: 3; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 0 | 32 | 0 | 0 | 0 | 6 | 4 | 0 | 1 | 0 | 0 | 0 | 569 | 612 |
| partly | 0 | 1 | 0 | 0 | 0 | 5 | 0 | 0 | 0 | 0 | 0 | 110 | 132 | 248 |
| model only | 0 | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 0 | 3 | 0 | 0 | 0 | 26 | 24 | 0 | 0 | 0 | 0 | 35 | 199 | 287 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 4 | 1 | 1 | 1 | 102 | 401 | 3 | 5 | 58 | 2 | 1467 | 2093 | 4148 |
| **all** | 10 | 43 | 1 | 1 | 1 | 139 | 429 | 3 | 6 | 58 | 2 | 1614 | 2993 | 5300 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 612 | 1 | 0 | 37 | 0 | 452 | 1102 |
| other | 0 | 0 | 3 | 16 | 0 | 288 | 307 |
| boundary | 0 | 115 | 2 | 35 | 0 | 1253 | 1405 |
| unknown | 0 | 132 | 0 | 199 | 0 | 2155 | 2486 |

Provable with Verus and not proven: 490.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 0 | 32 | 0 | 0 | 0 | 6 | 4 | 0 | 1 | 0 | 0 | 0 | 691 | 734 |
| partly | 0 | 1 | 0 | 0 | 0 | 5 | 31 | 0 | 0 | 0 | 0 | 82 | 132 | 251 |
| model only | 0 | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 0 | 1 | 0 | 0 | 0 | 25 | 20 | 0 | 0 | 0 | 0 | 29 | 173 | 248 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 14 | 12 | 1 | 1 | 1 | 105 | 505 | 3 | 6 | 69 | 2 | 1555 | 2005 | 4279 |
| **all** | 14 | 49 | 1 | 1 | 1 | 141 | 560 | 3 | 7 | 69 | 2 | 1668 | 3001 | 5517 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 734 | 32 | 0 | 33 | 0 | 509 | 1308 |
| other | 0 | 0 | 3 | 13 | 0 | 360 | 376 |
| boundary | 0 | 87 | 2 | 29 | 0 | 1348 | 1466 |
| unknown | 0 | 132 | 0 | 173 | 0 | 2062 | 2367 |

Provable with Verus and not proven: 574.

## Quality of the ledger

Classes of shipped unsafe code: 5405 by machine (3264 of them unknown), 706 by reading, 52 after an attempted proof.

No safety condition is written: unsafe-block 2022, unsafe-extern 203, unsafe-fn 575, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1570, function type 58, unsafe-block 4236, unsafe-extern 203, unsafe-fn 1725, unsafe-impl 9; 7801 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
