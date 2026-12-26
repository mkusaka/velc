# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 3 | 64 | 278 | 67 | 281 |
| external-body | 277 | 36 | 58 | 313 | 335 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 97 | 3 | 1 | 100 | 98 |
| global-asm | 123 | 32 | 71 | 155 | 194 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 32 | 1 | 0 | 33 | 32 |
| tracked-assume-new | 51 | 6 | 9 | 57 | 60 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 3005 | 389 | 428 | 3394 | 3433 |
| unsafe-extern | 168 | 19 | 13 | 187 | 181 |
| unsafe-fn | 1379 | 215 | 81 | 1594 | 1460 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5261 | 766 | 939 | 6027 | 6200 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3005 | 389 | 428 | 3394 | 3433 |
| unsafe-extern | 168 | 19 | 13 | 187 | 181 |
| unsafe-fn | 1379 | 215 | 81 | 1594 | 1460 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4562 | 623 | 522 | 5185 | 5084 |

Not in a shipped object: ghost, external-body: 3; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 5 | 32 | 0 | 0 | 0 | 0 | 5 | 0 | 1 | 0 | 0 | 14 | 555 | 612 |
| partly | 0 | 2 | 0 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 178 | 131 | 319 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 5 | 6 | 0 | 0 | 0 | 24 | 53 | 0 | 0 | 2 | 0 | 106 | 178 | 374 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 8 | 0 | 1 | 1 | 1 | 40 | 352 | 3 | 2 | 56 | 2 | 1530 | 1877 | 3873 |
| **all** | 18 | 43 | 1 | 1 | 1 | 71 | 411 | 3 | 5 | 58 | 2 | 1830 | 2741 | 5185 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 598 | 3 | 0 | 89 | 0 | 326 | 1016 |
| other | 0 | 0 | 5 | 23 | 0 | 294 | 322 |
| boundary | 14 | 185 | 2 | 84 | 0 | 1321 | 1606 |
| unknown | 0 | 131 | 0 | 178 | 0 | 1932 | 2241 |

Provable with Verus and not proven: 418.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 60 | 32 | 0 | 0 | 0 | 4 | 5 | 0 | 1 | 0 | 0 | 14 | 496 | 612 |
| partly | 5 | 2 | 0 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 165 | 131 | 311 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 5 | 6 | 0 | 0 | 0 | 39 | 55 | 0 | 0 | 18 | 0 | 107 | 152 | 382 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 1 | 37 | 282 | 3 | 1 | 37 | 2 | 1609 | 1789 | 3772 |
| **all** | 79 | 43 | 1 | 1 | 1 | 87 | 343 | 3 | 4 | 55 | 2 | 1897 | 2568 | 5084 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 598 | 8 | 0 | 106 | 0 | 307 | 1019 |
| other | 0 | 0 | 5 | 39 | 0 | 214 | 258 |
| boundary | 14 | 172 | 2 | 85 | 0 | 1410 | 1683 |
| unknown | 0 | 131 | 0 | 152 | 0 | 1841 | 2124 |

Provable with Verus and not proven: 421.

## Quality of the ledger

Classes of shipped unsafe code: 4866 by machine (2830 of them unknown), 791 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1619, unsafe-extern 198, unsafe-fn 515, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1573, function type 60, unsafe-block 3830, unsafe-extern 200, unsafe-fn 1675, unsafe-impl 10; 7348 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
