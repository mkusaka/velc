# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 3 | 64 | 278 | 67 | 281 |
| external-body | 241 | 45 | 13 | 286 | 254 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 94 | 7 | 0 | 101 | 94 |
| global-asm | 123 | 32 | 71 | 155 | 194 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 32 | 1 | 0 | 33 | 32 |
| tracked-assume-new | 43 | 14 | 0 | 57 | 43 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 3056 | 398 | 688 | 3454 | 3744 |
| unsafe-extern | 170 | 19 | 14 | 189 | 184 |
| unsafe-fn | 1346 | 229 | 161 | 1575 | 1507 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 5233 | 810 | 1225 | 6043 | 6458 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3056 | 398 | 688 | 3454 | 3744 |
| unsafe-extern | 170 | 19 | 14 | 189 | 184 |
| unsafe-fn | 1346 | 229 | 161 | 1575 | 1507 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 4581 | 646 | 863 | 5227 | 5444 |

Not in a shipped object: ghost, external-body: 3; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 2 | 34 | 0 | 0 | 0 | 0 | 5 | 0 | 1 | 0 | 0 | 12 | 557 | 611 |
| partly | 0 | 1 | 0 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 163 | 131 | 303 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 5 | 6 | 0 | 0 | 0 | 24 | 46 | 0 | 0 | 2 | 0 | 85 | 178 | 346 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 1 | 55 | 370 | 3 | 2 | 58 | 2 | 1485 | 1972 | 3960 |
| **all** | 17 | 44 | 1 | 1 | 1 | 86 | 422 | 3 | 5 | 60 | 2 | 1747 | 2838 | 5227 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 599 | 2 | 0 | 72 | 0 | 356 | 1029 |
| other | 0 | 0 | 5 | 23 | 0 | 295 | 323 |
| boundary | 12 | 170 | 2 | 73 | 0 | 1277 | 1534 |
| unknown | 0 | 131 | 0 | 178 | 0 | 2032 | 2341 |

Provable with Verus and not proven: 430.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 2 | 34 | 0 | 0 | 0 | 0 | 5 | 0 | 1 | 0 | 0 | 12 | 679 | 733 |
| partly | 0 | 1 | 0 | 0 | 0 | 6 | 31 | 0 | 2 | 0 | 0 | 135 | 131 | 306 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 5 | 4 | 0 | 0 | 0 | 23 | 42 | 0 | 0 | 2 | 0 | 79 | 152 | 307 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 14 | 8 | 1 | 1 | 1 | 58 | 474 | 3 | 3 | 69 | 2 | 1573 | 1884 | 4091 |
| **all** | 21 | 50 | 1 | 1 | 1 | 88 | 553 | 3 | 6 | 71 | 2 | 1801 | 2846 | 5444 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 721 | 33 | 0 | 68 | 0 | 413 | 1235 |
| other | 0 | 0 | 5 | 20 | 0 | 367 | 392 |
| boundary | 12 | 142 | 2 | 67 | 0 | 1372 | 1595 |
| unknown | 0 | 131 | 0 | 152 | 0 | 1939 | 2222 |

Provable with Verus and not proven: 514.

## Quality of the ledger

Classes of shipped unsafe code: 5210 by machine (3109 of them unknown), 829 by reading, 51 after an attempted proof.

No safety condition is written: unsafe-block 1931, unsafe-extern 201, unsafe-fn 564, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1572, function type 58, unsafe-block 4151, unsafe-extern 203, unsafe-fn 1737, unsafe-impl 9; 7730 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
