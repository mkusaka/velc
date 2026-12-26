# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 3 | 65 | 279 | 68 | 282 |
| external-body | 275 | 36 | 58 | 311 | 333 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 97 | 3 | 1 | 100 | 98 |
| global-asm | 132 | 32 | 71 | 164 | 203 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 33 | 1 | 0 | 34 | 33 |
| tracked-assume-new | 51 | 6 | 9 | 57 | 60 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 3011 | 389 | 428 | 3400 | 3439 |
| unsafe-extern | 172 | 19 | 13 | 191 | 185 |
| unsafe-fn | 1372 | 215 | 81 | 1587 | 1453 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5272 | 767 | 940 | 6039 | 6212 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3011 | 389 | 428 | 3400 | 3439 |
| unsafe-extern | 172 | 19 | 13 | 191 | 185 |
| unsafe-fn | 1372 | 215 | 81 | 1587 | 1453 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4565 | 623 | 522 | 5188 | 5087 |

Not in a shipped object: ghost, external-body: 3; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 5 | 34 | 0 | 0 | 0 | 0 | 5 | 0 | 1 | 0 | 0 | 16 | 555 | 616 |
| partly | 0 | 1 | 0 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 168 | 131 | 308 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 5 | 6 | 0 | 0 | 0 | 24 | 54 | 0 | 0 | 2 | 0 | 105 | 178 | 374 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 1 | 45 | 358 | 3 | 2 | 56 | 2 | 1543 | 1861 | 3883 |
| **all** | 20 | 44 | 1 | 1 | 1 | 76 | 418 | 3 | 5 | 58 | 2 | 1834 | 2725 | 5188 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 600 | 2 | 0 | 91 | 0 | 340 | 1033 |
| other | 0 | 0 | 5 | 23 | 0 | 298 | 326 |
| boundary | 16 | 175 | 2 | 82 | 0 | 1329 | 1604 |
| unknown | 0 | 131 | 0 | 178 | 0 | 1916 | 2225 |

Provable with Verus and not proven: 433.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 60 | 34 | 0 | 0 | 0 | 4 | 5 | 0 | 1 | 0 | 0 | 16 | 496 | 616 |
| partly | 5 | 1 | 0 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 155 | 131 | 300 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 5 | 6 | 0 | 0 | 0 | 39 | 56 | 0 | 0 | 18 | 0 | 106 | 152 | 382 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 11 | 0 | 1 | 1 | 1 | 42 | 288 | 3 | 1 | 37 | 2 | 1622 | 1773 | 3782 |
| **all** | 81 | 44 | 1 | 1 | 1 | 92 | 350 | 3 | 4 | 55 | 2 | 1901 | 2552 | 5087 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 600 | 7 | 0 | 108 | 0 | 321 | 1036 |
| other | 0 | 0 | 5 | 39 | 0 | 218 | 262 |
| boundary | 16 | 162 | 2 | 83 | 0 | 1418 | 1681 |
| unknown | 0 | 131 | 0 | 152 | 0 | 1825 | 2108 |

Provable with Verus and not proven: 436.

## Quality of the ledger

Classes of shipped unsafe code: 4873 by machine (2814 of them unknown), 786 by reading, 51 after an attempted proof.

No safety condition is written: unsafe-block 1625, unsafe-extern 202, unsafe-fn 514, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1576, function type 58, unsafe-block 3836, unsafe-extern 204, unsafe-fn 1668, unsafe-impl 10; 7352 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
