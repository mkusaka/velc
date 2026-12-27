# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 3 | 64 | 278 | 67 | 281 |
| external-body | 275 | 36 | 58 | 311 | 333 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 89 | 3 | 1 | 92 | 90 |
| global-asm | 123 | 32 | 71 | 155 | 194 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 32 | 1 | 0 | 33 | 32 |
| tracked-assume-new | 52 | 6 | 9 | 58 | 61 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 2966 | 389 | 428 | 3355 | 3394 |
| unsafe-extern | 168 | 19 | 13 | 187 | 181 |
| unsafe-fn | 1356 | 215 | 81 | 1571 | 1437 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5190 | 766 | 939 | 5956 | 6129 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2966 | 389 | 428 | 3355 | 3394 |
| unsafe-extern | 168 | 19 | 13 | 187 | 181 |
| unsafe-fn | 1356 | 215 | 81 | 1571 | 1437 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4500 | 623 | 522 | 5123 | 5022 |

Not in a shipped object: ghost, external-body: 3; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 5 | 32 | 0 | 0 | 0 | 5 | 0 | 1 | 0 | 0 | 17 | 523 | 583 |
| partly | 0 | 2 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 185 | 128 | 323 |
| model only | 0 | 3 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 3 | 2 | 0 | 0 | 24 | 59 | 0 | 4 | 2 | 0 | 112 | 161 | 367 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 8 | 0 | 1 | 1 | 38 | 351 | 2 | 8 | 69 | 68 | 1550 | 1747 | 3843 |
| **all** | 16 | 39 | 1 | 1 | 69 | 416 | 2 | 15 | 71 | 68 | 1866 | 2559 | 5123 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 566 | 3 | 0 | 57 | 0 | 315 | 941 |
| other | 0 | 0 | 5 | 47 | 0 | 302 | 354 |
| boundary | 17 | 192 | 2 | 102 | 0 | 1428 | 1741 |
| unknown | 0 | 128 | 0 | 161 | 0 | 1798 | 2087 |

Provable with Verus and not proven: 375.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 60 | 32 | 0 | 0 | 4 | 5 | 0 | 1 | 0 | 0 | 17 | 464 | 583 |
| partly | 5 | 2 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 172 | 128 | 315 |
| model only | 0 | 3 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 3 | 2 | 0 | 0 | 39 | 61 | 0 | 4 | 18 | 0 | 113 | 135 | 375 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 35 | 281 | 2 | 7 | 50 | 68 | 1629 | 1659 | 3742 |
| **all** | 77 | 39 | 1 | 1 | 85 | 348 | 2 | 14 | 68 | 68 | 1933 | 2386 | 5022 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 566 | 8 | 0 | 74 | 0 | 296 | 944 |
| other | 0 | 0 | 5 | 63 | 0 | 222 | 290 |
| boundary | 17 | 179 | 2 | 103 | 0 | 1517 | 1818 |
| unknown | 0 | 128 | 0 | 135 | 0 | 1707 | 1970 |

Provable with Verus and not proven: 378.

## Quality of the ledger

Classes of shipped unsafe code: 4651 by machine (2648 of them unknown), 946 by reading, 48 after an attempted proof.

No safety condition is written: unsafe-block 1603, unsafe-extern 198, unsafe-fn 506, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1573, function type 60, unsafe-block 3791, unsafe-extern 200, unsafe-fn 1652, unsafe-impl 10; 7286 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
