# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 3 | 64 | 278 | 67 | 281 |
| external-body | 265 | 45 | 13 | 310 | 278 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 94 | 7 | 0 | 101 | 94 |
| global-asm | 123 | 32 | 71 | 155 | 194 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 33 | 1 | 0 | 34 | 33 |
| tracked-assume-new | 43 | 14 | 0 | 57 | 43 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 2986 | 398 | 688 | 3384 | 3674 |
| unsafe-extern | 170 | 19 | 14 | 189 | 184 |
| unsafe-fn | 1353 | 229 | 161 | 1582 | 1514 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5196 | 810 | 1225 | 6006 | 6421 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2986 | 398 | 688 | 3384 | 3674 |
| unsafe-extern | 170 | 19 | 14 | 189 | 184 |
| unsafe-fn | 1353 | 229 | 161 | 1582 | 1514 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4519 | 646 | 863 | 5165 | 5382 |

Not in a shipped object: ghost, external-body: 3; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 5 | 34 | 0 | 0 | 0 | 0 | 5 | 0 | 1 | 0 | 0 | 16 | 557 | 618 |
| partly | 0 | 1 | 0 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 168 | 131 | 308 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 5 | 6 | 0 | 0 | 0 | 24 | 53 | 0 | 0 | 2 | 0 | 105 | 178 | 373 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 1 | 45 | 355 | 3 | 2 | 56 | 2 | 1537 | 1846 | 3859 |
| **all** | 20 | 44 | 1 | 1 | 1 | 76 | 414 | 3 | 5 | 58 | 2 | 1828 | 2712 | 5165 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 602 | 2 | 0 | 90 | 0 | 337 | 1031 |
| other | 0 | 0 | 5 | 23 | 0 | 296 | 324 |
| boundary | 16 | 175 | 2 | 82 | 0 | 1325 | 1600 |
| unknown | 0 | 131 | 0 | 178 | 0 | 1901 | 2210 |

Provable with Verus and not proven: 429.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 5 | 34 | 0 | 0 | 0 | 0 | 5 | 0 | 1 | 0 | 0 | 16 | 679 | 740 |
| partly | 0 | 1 | 0 | 0 | 0 | 6 | 31 | 0 | 2 | 0 | 0 | 140 | 131 | 311 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 5 | 4 | 0 | 0 | 0 | 23 | 49 | 0 | 0 | 2 | 0 | 99 | 152 | 334 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 14 | 8 | 1 | 1 | 1 | 48 | 459 | 3 | 3 | 67 | 2 | 1625 | 1758 | 3990 |
| **all** | 24 | 50 | 1 | 1 | 1 | 78 | 545 | 3 | 6 | 69 | 2 | 1882 | 2720 | 5382 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 724 | 33 | 0 | 86 | 0 | 394 | 1237 |
| other | 0 | 0 | 5 | 20 | 0 | 368 | 393 |
| boundary | 16 | 147 | 2 | 76 | 0 | 1420 | 1661 |
| unknown | 0 | 131 | 0 | 152 | 0 | 1808 | 2091 |

Provable with Verus and not proven: 513.

## Quality of the ledger

Classes of shipped unsafe code: 5055 by machine (2983 of them unknown), 922 by reading, 51 after an attempted proof.

No safety condition is written: unsafe-block 1859, unsafe-extern 201, unsafe-fn 560, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1572, function type 58, unsafe-block 4081, unsafe-extern 203, unsafe-fn 1744, unsafe-impl 10; 7668 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
