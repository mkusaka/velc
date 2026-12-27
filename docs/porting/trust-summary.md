# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 4 | 65 | 279 | 69 | 283 |
| external-body | 293 | 36 | 58 | 329 | 351 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 68 | 1 | 1 | 69 | 69 |
| global-asm | 132 | 32 | 71 | 164 | 203 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 24 | 1 | 0 | 25 | 24 |
| tracked-assume-new | 59 | 6 | 9 | 65 | 68 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 2961 | 389 | 428 | 3350 | 3389 |
| unsafe-extern | 170 | 19 | 13 | 189 | 183 |
| unsafe-fn | 1364 | 215 | 81 | 1579 | 1445 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5201 | 765 | 940 | 5966 | 6141 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2961 | 389 | 428 | 3350 | 3389 |
| unsafe-extern | 170 | 19 | 13 | 189 | 183 |
| unsafe-fn | 1364 | 215 | 81 | 1579 | 1445 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4505 | 623 | 522 | 5128 | 5027 |

Not in a shipped object: ghost, external-body: 4; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 5 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 17 | 496 | 574 |
| partly | 0 | 2 | 0 | 0 | 9 | 0 | 0 | 2 | 0 | 0 | 185 | 131 | 329 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 3 | 3 | 0 | 0 | 24 | 59 | 0 | 4 | 2 | 2 | 130 | 147 | 374 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 8 | 0 | 1 | 1 | 39 | 350 | 2 | 3 | 55 | 59 | 1660 | 1667 | 3845 |
| **all** | 16 | 39 | 1 | 1 | 91 | 415 | 2 | 10 | 57 | 61 | 1994 | 2441 | 5128 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 557 | 6 | 0 | 53 | 0 | 318 | 934 |
| other | 0 | 0 | 4 | 48 | 0 | 302 | 354 |
| boundary | 17 | 192 | 2 | 126 | 0 | 1508 | 1845 |
| unknown | 0 | 131 | 0 | 147 | 0 | 1717 | 1995 |

Provable with Verus and not proven: 377.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 60 | 32 | 0 | 0 | 22 | 5 | 0 | 1 | 0 | 0 | 17 | 437 | 574 |
| partly | 5 | 2 | 0 | 0 | 9 | 0 | 0 | 2 | 0 | 0 | 172 | 131 | 321 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 3 | 3 | 0 | 0 | 39 | 61 | 0 | 4 | 18 | 2 | 131 | 121 | 382 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 36 | 280 | 2 | 2 | 36 | 59 | 1739 | 1579 | 3744 |
| **all** | 77 | 39 | 1 | 1 | 107 | 347 | 2 | 9 | 54 | 61 | 2061 | 2268 | 5027 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 557 | 11 | 0 | 70 | 0 | 299 | 937 |
| other | 0 | 0 | 4 | 64 | 0 | 222 | 290 |
| boundary | 17 | 179 | 2 | 127 | 0 | 1597 | 1922 |
| unknown | 0 | 131 | 0 | 121 | 0 | 1626 | 1878 |

Provable with Verus and not proven: 380.

## Quality of the ledger

Classes of shipped unsafe code: 4553 by machine (2530 of them unknown), 1051 by reading, 46 after an attempted proof.

No safety condition is written: unsafe-block 1590, unsafe-extern 200, unsafe-fn 508, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1576, function type 60, unsafe-block 3786, unsafe-extern 202, unsafe-fn 1660, unsafe-impl 10; 7294 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
