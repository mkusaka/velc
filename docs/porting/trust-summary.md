# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 3 | 64 | 278 | 67 | 281 |
| external-body | 278 | 36 | 58 | 314 | 336 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 89 | 3 | 1 | 92 | 90 |
| global-asm | 123 | 32 | 71 | 155 | 194 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 32 | 1 | 0 | 33 | 32 |
| tracked-assume-new | 52 | 6 | 9 | 58 | 61 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 2952 | 389 | 428 | 3341 | 3380 |
| unsafe-extern | 168 | 19 | 13 | 187 | 181 |
| unsafe-fn | 1357 | 215 | 81 | 1572 | 1438 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5180 | 766 | 939 | 5946 | 6119 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2952 | 389 | 428 | 3341 | 3380 |
| unsafe-extern | 168 | 19 | 13 | 187 | 181 |
| unsafe-fn | 1357 | 215 | 81 | 1572 | 1438 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4487 | 623 | 522 | 5110 | 5009 |

Not in a shipped object: ghost, external-body: 3; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 5 | 32 | 0 | 0 | 0 | 5 | 0 | 1 | 0 | 0 | 17 | 523 | 583 |
| partly | 0 | 2 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 187 | 128 | 325 |
| model only | 0 | 3 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 3 | 2 | 0 | 0 | 24 | 62 | 0 | 4 | 2 | 0 | 112 | 161 | 370 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 8 | 0 | 1 | 1 | 37 | 376 | 37 | 11 | 77 | 72 | 1553 | 1652 | 3825 |
| **all** | 16 | 39 | 1 | 1 | 68 | 444 | 37 | 18 | 79 | 72 | 1871 | 2464 | 5110 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 566 | 3 | 0 | 57 | 0 | 311 | 937 |
| other | 0 | 0 | 5 | 50 | 0 | 334 | 389 |
| boundary | 17 | 194 | 2 | 102 | 0 | 1479 | 1794 |
| unknown | 0 | 128 | 0 | 161 | 0 | 1701 | 1990 |

Provable with Verus and not proven: 371.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 60 | 32 | 0 | 0 | 4 | 5 | 0 | 1 | 0 | 0 | 17 | 464 | 583 |
| partly | 5 | 2 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 174 | 128 | 317 |
| model only | 0 | 3 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 3 | 2 | 0 | 0 | 39 | 64 | 0 | 4 | 18 | 0 | 113 | 135 | 378 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 34 | 306 | 37 | 10 | 58 | 72 | 1632 | 1564 | 3724 |
| **all** | 77 | 39 | 1 | 1 | 84 | 376 | 37 | 17 | 76 | 72 | 1938 | 2291 | 5009 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 566 | 8 | 0 | 74 | 0 | 292 | 940 |
| other | 0 | 0 | 5 | 66 | 0 | 254 | 325 |
| boundary | 17 | 181 | 2 | 103 | 0 | 1568 | 1871 |
| unknown | 0 | 128 | 0 | 135 | 0 | 1610 | 1873 |

Provable with Verus and not proven: 374.

## Quality of the ledger

Classes of shipped unsafe code: 4528 by machine (2553 of them unknown), 1056 by reading, 48 after an attempted proof.

No safety condition is written: unsafe-block 1589, unsafe-extern 198, unsafe-fn 503, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1573, function type 60, unsafe-block 3777, unsafe-extern 200, unsafe-fn 1653, unsafe-impl 10; 7273 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
