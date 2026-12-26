# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 3 | 64 | 278 | 67 | 281 |
| external-body | 282 | 36 | 58 | 318 | 340 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 97 | 3 | 1 | 100 | 98 |
| global-asm | 123 | 32 | 71 | 155 | 194 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 31 | 1 | 0 | 32 | 31 |
| tracked-assume-new | 51 | 6 | 9 | 57 | 60 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 3007 | 389 | 428 | 3396 | 3435 |
| unsafe-extern | 168 | 19 | 13 | 187 | 181 |
| unsafe-fn | 1380 | 215 | 81 | 1595 | 1461 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5268 | 766 | 939 | 6034 | 6207 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3007 | 389 | 428 | 3396 | 3435 |
| unsafe-extern | 168 | 19 | 13 | 187 | 181 |
| unsafe-fn | 1380 | 215 | 81 | 1595 | 1461 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4565 | 623 | 522 | 5188 | 5087 |

Not in a shipped object: ghost, external-body: 3; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 5 | 32 | 0 | 0 | 0 | 0 | 5 | 0 | 1 | 0 | 0 | 14 | 555 | 612 |
| partly | 0 | 2 | 0 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 181 | 131 | 322 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 3 | 6 | 0 | 0 | 0 | 24 | 57 | 0 | 0 | 2 | 0 | 109 | 178 | 379 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 8 | 0 | 1 | 1 | 1 | 39 | 349 | 3 | 2 | 56 | 2 | 1529 | 1877 | 3868 |
| **all** | 16 | 43 | 1 | 1 | 1 | 70 | 412 | 3 | 5 | 58 | 2 | 1835 | 2741 | 5188 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 598 | 3 | 0 | 80 | 0 | 321 | 1002 |
| other | 0 | 0 | 5 | 32 | 0 | 295 | 332 |
| boundary | 14 | 188 | 2 | 89 | 0 | 1320 | 1613 |
| unknown | 0 | 131 | 0 | 178 | 0 | 1932 | 2241 |

Provable with Verus and not proven: 404.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 60 | 32 | 0 | 0 | 0 | 4 | 5 | 0 | 1 | 0 | 0 | 14 | 496 | 612 |
| partly | 5 | 2 | 0 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 168 | 131 | 314 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 3 | 6 | 0 | 0 | 0 | 39 | 59 | 0 | 0 | 18 | 0 | 110 | 152 | 387 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 1 | 36 | 279 | 3 | 1 | 37 | 2 | 1608 | 1789 | 3767 |
| **all** | 77 | 43 | 1 | 1 | 1 | 86 | 344 | 3 | 4 | 55 | 2 | 1902 | 2568 | 5087 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 598 | 8 | 0 | 97 | 0 | 302 | 1005 |
| other | 0 | 0 | 5 | 48 | 0 | 215 | 268 |
| boundary | 14 | 175 | 2 | 90 | 0 | 1409 | 1690 |
| unknown | 0 | 131 | 0 | 152 | 0 | 1841 | 2124 |

Provable with Verus and not proven: 407.

## Quality of the ledger

Classes of shipped unsafe code: 4856 by machine (2830 of them unknown), 804 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1619, unsafe-extern 198, unsafe-fn 515, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1573, function type 60, unsafe-block 3832, unsafe-extern 200, unsafe-fn 1676, unsafe-impl 10; 7351 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
