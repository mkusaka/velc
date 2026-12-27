# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 3 | 64 | 278 | 67 | 281 |
| external-body | 277 | 36 | 58 | 313 | 335 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 89 | 3 | 1 | 92 | 90 |
| global-asm | 123 | 32 | 71 | 155 | 194 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 32 | 1 | 0 | 33 | 32 |
| tracked-assume-new | 52 | 6 | 9 | 58 | 61 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 2974 | 389 | 428 | 3363 | 3402 |
| unsafe-extern | 168 | 19 | 13 | 187 | 181 |
| unsafe-fn | 1361 | 215 | 81 | 1576 | 1442 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5205 | 766 | 939 | 5971 | 6144 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2974 | 389 | 428 | 3363 | 3402 |
| unsafe-extern | 168 | 19 | 13 | 187 | 181 |
| unsafe-fn | 1361 | 215 | 81 | 1576 | 1442 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4513 | 623 | 522 | 5136 | 5035 |

Not in a shipped object: ghost, external-body: 3; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 5 | 32 | 0 | 0 | 0 | 5 | 0 | 1 | 0 | 0 | 17 | 532 | 592 |
| partly | 0 | 2 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 183 | 131 | 324 |
| model only | 0 | 3 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 3 | 2 | 0 | 0 | 24 | 59 | 0 | 4 | 2 | 0 | 112 | 164 | 370 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 8 | 0 | 1 | 1 | 38 | 351 | 2 | 6 | 53 | 57 | 1545 | 1781 | 3843 |
| **all** | 16 | 39 | 1 | 1 | 69 | 416 | 2 | 13 | 55 | 57 | 1859 | 2608 | 5136 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 575 | 3 | 0 | 57 | 0 | 315 | 950 |
| other | 0 | 0 | 5 | 47 | 0 | 300 | 352 |
| boundary | 17 | 190 | 2 | 102 | 0 | 1395 | 1706 |
| unknown | 0 | 131 | 0 | 164 | 0 | 1833 | 2128 |

Provable with Verus and not proven: 375.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 60 | 32 | 0 | 0 | 4 | 5 | 0 | 1 | 0 | 0 | 17 | 473 | 592 |
| partly | 5 | 2 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 170 | 131 | 316 |
| model only | 0 | 3 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 3 | 2 | 0 | 0 | 39 | 61 | 0 | 4 | 18 | 0 | 113 | 138 | 378 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 35 | 281 | 2 | 5 | 34 | 57 | 1624 | 1693 | 3742 |
| **all** | 77 | 39 | 1 | 1 | 85 | 348 | 2 | 12 | 52 | 57 | 1926 | 2435 | 5035 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 575 | 8 | 0 | 74 | 0 | 296 | 953 |
| other | 0 | 0 | 5 | 63 | 0 | 220 | 288 |
| boundary | 17 | 177 | 2 | 103 | 0 | 1484 | 1783 |
| unknown | 0 | 131 | 0 | 138 | 0 | 1742 | 2011 |

Provable with Verus and not proven: 378.

## Quality of the ledger

Classes of shipped unsafe code: 4710 by machine (2697 of them unknown), 900 by reading, 48 after an attempted proof.

No safety condition is written: unsafe-block 1607, unsafe-extern 198, unsafe-fn 510, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1573, function type 60, unsafe-block 3799, unsafe-extern 200, unsafe-fn 1657, unsafe-impl 10; 7299 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
