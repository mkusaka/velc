# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 3 | 64 | 278 | 67 | 281 |
| external-body | 257 | 45 | 13 | 302 | 270 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 94 | 7 | 0 | 101 | 94 |
| global-asm | 123 | 32 | 71 | 155 | 194 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 33 | 1 | 0 | 34 | 33 |
| tracked-assume-new | 43 | 14 | 0 | 57 | 43 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 3015 | 398 | 688 | 3413 | 3703 |
| unsafe-extern | 170 | 19 | 14 | 189 | 184 |
| unsafe-fn | 1349 | 229 | 161 | 1578 | 1510 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5213 | 810 | 1225 | 6023 | 6438 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3015 | 398 | 688 | 3413 | 3703 |
| unsafe-extern | 170 | 19 | 14 | 189 | 184 |
| unsafe-fn | 1349 | 229 | 161 | 1578 | 1510 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4544 | 646 | 863 | 5190 | 5407 |

Not in a shipped object: ghost, external-body: 3; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 5 | 34 | 0 | 0 | 0 | 0 | 5 | 0 | 1 | 0 | 0 | 12 | 557 | 614 |
| partly | 0 | 1 | 0 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 165 | 131 | 305 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 5 | 6 | 0 | 0 | 0 | 24 | 51 | 0 | 0 | 2 | 0 | 97 | 178 | 363 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 1 | 53 | 365 | 3 | 2 | 56 | 2 | 1498 | 1909 | 3901 |
| **all** | 20 | 44 | 1 | 1 | 1 | 84 | 422 | 3 | 5 | 58 | 2 | 1774 | 2775 | 5190 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 602 | 2 | 0 | 85 | 0 | 349 | 1038 |
| other | 0 | 0 | 5 | 23 | 0 | 296 | 324 |
| boundary | 12 | 172 | 2 | 77 | 0 | 1290 | 1553 |
| unknown | 0 | 131 | 0 | 178 | 0 | 1966 | 2275 |

Provable with Verus and not proven: 436.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 5 | 34 | 0 | 0 | 0 | 0 | 5 | 0 | 1 | 0 | 0 | 12 | 679 | 736 |
| partly | 0 | 1 | 0 | 0 | 0 | 6 | 31 | 0 | 2 | 0 | 0 | 137 | 131 | 308 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 5 | 4 | 0 | 0 | 0 | 23 | 47 | 0 | 0 | 2 | 0 | 91 | 152 | 324 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 14 | 8 | 1 | 1 | 1 | 56 | 469 | 3 | 3 | 67 | 2 | 1586 | 1821 | 4032 |
| **all** | 24 | 50 | 1 | 1 | 1 | 86 | 553 | 3 | 6 | 69 | 2 | 1828 | 2783 | 5407 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 724 | 33 | 0 | 81 | 0 | 406 | 1244 |
| other | 0 | 0 | 5 | 20 | 0 | 368 | 393 |
| boundary | 12 | 144 | 2 | 71 | 0 | 1385 | 1614 |
| unknown | 0 | 131 | 0 | 152 | 0 | 1873 | 2156 |

Provable with Verus and not proven: 520.

## Quality of the ledger

Classes of shipped unsafe code: 5140 by machine (3046 of them unknown), 862 by reading, 51 after an attempted proof.

No safety condition is written: unsafe-block 1868, unsafe-extern 201, unsafe-fn 562, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1572, function type 58, unsafe-block 4110, unsafe-extern 203, unsafe-fn 1740, unsafe-impl 10; 7693 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
