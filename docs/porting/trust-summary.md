# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 3 | 64 | 278 | 67 | 281 |
| external-body | 283 | 36 | 58 | 319 | 341 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 97 | 3 | 1 | 100 | 98 |
| global-asm | 123 | 32 | 71 | 155 | 194 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 32 | 1 | 0 | 33 | 32 |
| tracked-assume-new | 51 | 6 | 9 | 57 | 60 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 3009 | 389 | 428 | 3398 | 3437 |
| unsafe-extern | 168 | 19 | 13 | 187 | 181 |
| unsafe-fn | 1381 | 215 | 81 | 1596 | 1462 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5273 | 766 | 939 | 6039 | 6212 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3009 | 389 | 428 | 3398 | 3437 |
| unsafe-extern | 168 | 19 | 13 | 187 | 181 |
| unsafe-fn | 1381 | 215 | 81 | 1596 | 1462 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4568 | 623 | 522 | 5191 | 5090 |

Not in a shipped object: ghost, external-body: 3; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 5 | 32 | 0 | 0 | 0 | 5 | 0 | 1 | 0 | 0 | 16 | 555 | 614 |
| partly | 0 | 2 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 182 | 131 | 323 |
| model only | 0 | 3 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 3 | 2 | 0 | 0 | 24 | 57 | 0 | 4 | 2 | 0 | 111 | 178 | 381 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 8 | 0 | 1 | 1 | 39 | 348 | 2 | 2 | 56 | 2 | 1530 | 1877 | 3866 |
| **all** | 16 | 39 | 1 | 1 | 70 | 411 | 2 | 9 | 58 | 2 | 1841 | 2741 | 5191 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 598 | 3 | 0 | 57 | 0 | 318 | 976 |
| other | 0 | 0 | 5 | 45 | 0 | 295 | 345 |
| boundary | 16 | 189 | 2 | 101 | 0 | 1321 | 1629 |
| unknown | 0 | 131 | 0 | 178 | 0 | 1932 | 2241 |

Provable with Verus and not proven: 378.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 60 | 32 | 0 | 0 | 4 | 5 | 0 | 1 | 0 | 0 | 16 | 496 | 614 |
| partly | 5 | 2 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 169 | 131 | 315 |
| model only | 0 | 3 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 3 | 2 | 0 | 0 | 39 | 59 | 0 | 4 | 18 | 0 | 112 | 152 | 389 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 36 | 278 | 2 | 1 | 37 | 2 | 1609 | 1789 | 3765 |
| **all** | 77 | 39 | 1 | 1 | 86 | 343 | 2 | 8 | 55 | 2 | 1908 | 2568 | 5090 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 598 | 8 | 0 | 74 | 0 | 299 | 979 |
| other | 0 | 0 | 5 | 61 | 0 | 215 | 281 |
| boundary | 16 | 176 | 2 | 102 | 0 | 1410 | 1706 |
| unknown | 0 | 131 | 0 | 152 | 0 | 1841 | 2124 |

Provable with Verus and not proven: 381.

## Quality of the ledger

Classes of shipped unsafe code: 4856 by machine (2830 of them unknown), 809 by reading, 48 after an attempted proof.

No safety condition is written: unsafe-block 1619, unsafe-extern 198, unsafe-fn 515, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1573, function type 60, unsafe-block 3834, unsafe-extern 200, unsafe-fn 1677, unsafe-impl 10; 7354 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
