# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 3 | 64 | 278 | 67 | 281 |
| external-body | 271 | 36 | 58 | 307 | 329 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 97 | 3 | 1 | 100 | 98 |
| global-asm | 123 | 32 | 71 | 155 | 194 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 32 | 1 | 0 | 33 | 32 |
| tracked-assume-new | 51 | 6 | 9 | 57 | 60 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 3007 | 389 | 428 | 3396 | 3435 |
| unsafe-extern | 171 | 19 | 13 | 190 | 184 |
| unsafe-fn | 1374 | 215 | 81 | 1589 | 1455 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5255 | 766 | 939 | 6021 | 6194 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3007 | 389 | 428 | 3396 | 3435 |
| unsafe-extern | 171 | 19 | 13 | 190 | 184 |
| unsafe-fn | 1374 | 215 | 81 | 1589 | 1455 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4562 | 623 | 522 | 5185 | 5084 |

Not in a shipped object: ghost, external-body: 3; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 5 | 32 | 0 | 0 | 0 | 0 | 5 | 0 | 1 | 0 | 0 | 13 | 555 | 611 |
| partly | 0 | 2 | 0 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 168 | 131 | 309 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 5 | 6 | 0 | 0 | 0 | 24 | 51 | 0 | 0 | 2 | 0 | 103 | 178 | 369 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 8 | 0 | 1 | 1 | 1 | 44 | 355 | 3 | 2 | 56 | 2 | 1539 | 1877 | 3889 |
| **all** | 18 | 43 | 1 | 1 | 1 | 75 | 412 | 3 | 5 | 58 | 2 | 1825 | 2741 | 5185 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 598 | 3 | 0 | 90 | 0 | 334 | 1025 |
| other | 0 | 0 | 5 | 21 | 0 | 297 | 323 |
| boundary | 13 | 175 | 2 | 80 | 0 | 1326 | 1596 |
| unknown | 0 | 131 | 0 | 178 | 0 | 1932 | 2241 |

Provable with Verus and not proven: 427.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 60 | 32 | 0 | 0 | 0 | 4 | 5 | 0 | 1 | 0 | 0 | 13 | 496 | 611 |
| partly | 5 | 2 | 0 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 155 | 131 | 301 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 5 | 6 | 0 | 0 | 0 | 39 | 53 | 0 | 0 | 18 | 0 | 104 | 152 | 377 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 1 | 41 | 285 | 3 | 1 | 37 | 2 | 1618 | 1789 | 3788 |
| **all** | 79 | 43 | 1 | 1 | 1 | 91 | 344 | 3 | 4 | 55 | 2 | 1892 | 2568 | 5084 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 598 | 8 | 0 | 107 | 0 | 315 | 1028 |
| other | 0 | 0 | 5 | 37 | 0 | 217 | 259 |
| boundary | 13 | 162 | 2 | 81 | 0 | 1415 | 1673 |
| unknown | 0 | 131 | 0 | 152 | 0 | 1841 | 2124 |

Provable with Verus and not proven: 430.

## Quality of the ledger

Classes of shipped unsafe code: 4879 by machine (2830 of them unknown), 778 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1621, unsafe-extern 201, unsafe-fn 515, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1573, function type 60, unsafe-block 3832, unsafe-extern 203, unsafe-fn 1670, unsafe-impl 10; 7348 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
