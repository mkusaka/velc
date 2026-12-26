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
| partly | 0 | 1 | 0 | 0 | 0 | 5 | 0 | 0 | 0 | 0 | 0 | 111 | 131 | 248 |
| model only | 0 | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 0 | 5 | 0 | 0 | 0 | 26 | 41 | 0 | 0 | 0 | 0 | 37 | 178 | 287 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 4 | 1 | 1 | 1 | 102 | 428 | 3 | 5 | 63 | 2 | 1478 | 2050 | 4148 |
| **all** | 10 | 45 | 1 | 1 | 1 | 139 | 473 | 3 | 6 | 63 | 2 | 1628 | 2928 | 5300 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 612 | 1 | 0 | 56 | 0 | 479 | 1148 |
| other | 0 | 0 | 3 | 16 | 0 | 299 | 318 |
| boundary | 0 | 116 | 2 | 37 | 0 | 1259 | 1414 |
| unknown | 0 | 131 | 0 | 178 | 0 | 2111 | 2420 |

Provable with Verus and not proven: 536.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 0 | 32 | 0 | 0 | 0 | 6 | 4 | 0 | 1 | 0 | 0 | 0 | 691 | 734 |
| partly | 0 | 1 | 0 | 0 | 0 | 5 | 31 | 0 | 0 | 0 | 0 | 83 | 131 | 251 |
| model only | 0 | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 0 | 3 | 0 | 0 | 0 | 25 | 37 | 0 | 0 | 0 | 0 | 31 | 152 | 248 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 14 | 12 | 1 | 1 | 1 | 105 | 532 | 3 | 6 | 74 | 2 | 1566 | 1962 | 4279 |
| **all** | 14 | 51 | 1 | 1 | 1 | 141 | 604 | 3 | 7 | 74 | 2 | 1682 | 2936 | 5517 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 734 | 32 | 0 | 52 | 0 | 536 | 1354 |
| other | 0 | 0 | 3 | 13 | 0 | 371 | 387 |
| boundary | 0 | 88 | 2 | 31 | 0 | 1354 | 1475 |
| unknown | 0 | 131 | 0 | 152 | 0 | 2018 | 2301 |

Provable with Verus and not proven: 620.

## Quality of the ledger

Classes of shipped unsafe code: 5339 by machine (3199 of them unknown), 772 by reading, 52 after an attempted proof.

No safety condition is written: unsafe-block 2022, unsafe-extern 203, unsafe-fn 575, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1570, function type 58, unsafe-block 4236, unsafe-extern 203, unsafe-fn 1725, unsafe-impl 9; 7801 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
