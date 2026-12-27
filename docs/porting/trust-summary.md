# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 4 | 65 | 279 | 69 | 283 |
| external-body | 294 | 36 | 58 | 330 | 352 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 68 | 1 | 1 | 69 | 69 |
| global-asm | 132 | 32 | 71 | 164 | 203 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 24 | 1 | 0 | 25 | 24 |
| tracked-assume-new | 59 | 6 | 9 | 65 | 68 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 2937 | 389 | 428 | 3326 | 3365 |
| unsafe-extern | 170 | 19 | 13 | 189 | 183 |
| unsafe-fn | 1357 | 215 | 81 | 1572 | 1438 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5171 | 765 | 940 | 5936 | 6111 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2937 | 389 | 428 | 3326 | 3365 |
| unsafe-extern | 170 | 19 | 13 | 189 | 183 |
| unsafe-fn | 1357 | 215 | 81 | 1572 | 1438 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4474 | 623 | 522 | 5097 | 4996 |

Not in a shipped object: ghost, external-body: 4; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 5 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 17 | 487 | 565 |
| partly | 0 | 2 | 0 | 0 | 9 | 0 | 0 | 2 | 0 | 0 | 189 | 128 | 330 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 3 | 3 | 0 | 0 | 24 | 61 | 0 | 4 | 2 | 2 | 130 | 145 | 374 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 8 | 0 | 1 | 1 | 37 | 377 | 37 | 12 | 79 | 74 | 1674 | 1522 | 3822 |
| **all** | 16 | 39 | 1 | 1 | 89 | 444 | 37 | 19 | 81 | 76 | 2012 | 2282 | 5097 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 548 | 6 | 0 | 53 | 0 | 313 | 920 |
| other | 0 | 0 | 4 | 50 | 0 | 338 | 392 |
| boundary | 17 | 196 | 2 | 126 | 0 | 1602 | 1943 |
| unknown | 0 | 128 | 0 | 145 | 0 | 1569 | 1842 |

Provable with Verus and not proven: 372.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 60 | 32 | 0 | 0 | 22 | 5 | 0 | 1 | 0 | 0 | 17 | 428 | 565 |
| partly | 5 | 2 | 0 | 0 | 9 | 0 | 0 | 2 | 0 | 0 | 176 | 128 | 322 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 3 | 3 | 0 | 0 | 39 | 63 | 0 | 4 | 18 | 2 | 131 | 119 | 382 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 34 | 307 | 37 | 11 | 60 | 74 | 1753 | 1434 | 3721 |
| **all** | 77 | 39 | 1 | 1 | 105 | 376 | 37 | 18 | 78 | 76 | 2079 | 2109 | 4996 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 548 | 11 | 0 | 70 | 0 | 294 | 923 |
| other | 0 | 0 | 4 | 66 | 0 | 258 | 328 |
| boundary | 17 | 183 | 2 | 127 | 0 | 1691 | 2020 |
| unknown | 0 | 128 | 0 | 119 | 0 | 1478 | 1725 |

Provable with Verus and not proven: 375.

## Quality of the ledger

Classes of shipped unsafe code: 4350 by machine (2371 of them unknown), 1223 by reading, 46 after an attempted proof.

No safety condition is written: unsafe-block 1572, unsafe-extern 200, unsafe-fn 501, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1576, function type 60, unsafe-block 3762, unsafe-extern 202, unsafe-fn 1653, unsafe-impl 10; 7263 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
