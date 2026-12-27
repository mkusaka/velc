# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 277 | 68 | 282 |
| external-body | 316 | 14 | 3 | 330 | 319 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 69 | 0 | 0 | 69 | 69 |
| global-asm | 141 | 23 | 71 | 164 | 212 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 25 | 0 | 0 | 25 | 25 |
| tracked-assume-new | 65 | 0 | 1 | 65 | 66 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 3129 | 205 | 309 | 3334 | 3438 |
| unsafe-extern | 178 | 11 | 8 | 189 | 186 |
| unsafe-fn | 1482 | 99 | 64 | 1581 | 1546 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5536 | 416 | 733 | 5952 | 6269 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3129 | 205 | 309 | 3334 | 3438 |
| unsafe-extern | 178 | 11 | 8 | 189 | 186 |
| unsafe-fn | 1482 | 99 | 64 | 1581 | 1546 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4799 | 315 | 381 | 5114 | 5180 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 5 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 17 | 496 | 574 |
| partly | 0 | 2 | 0 | 0 | 9 | 0 | 0 | 2 | 0 | 0 | 187 | 131 | 331 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 3 | 3 | 0 | 0 | 24 | 59 | 0 | 4 | 2 | 2 | 131 | 147 | 375 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 8 | 0 | 1 | 1 | 39 | 352 | 2 | 3 | 50 | 59 | 1661 | 1652 | 3828 |
| **all** | 16 | 39 | 1 | 1 | 91 | 417 | 2 | 10 | 52 | 61 | 1998 | 2426 | 5114 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 557 | 6 | 0 | 53 | 0 | 320 | 936 |
| other | 0 | 0 | 4 | 48 | 0 | 302 | 354 |
| boundary | 17 | 194 | 2 | 127 | 0 | 1509 | 1849 |
| unknown | 0 | 131 | 0 | 147 | 0 | 1697 | 1975 |

Provable with Verus and not proven: 379.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 5 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 17 | 456 | 534 |
| partly | 0 | 2 | 0 | 0 | 9 | 0 | 0 | 2 | 0 | 0 | 201 | 131 | 345 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 3 | 3 | 0 | 0 | 24 | 59 | 0 | 4 | 2 | 2 | 133 | 121 | 351 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 40 | 368 | 2 | 4 | 51 | 59 | 1784 | 1624 | 3944 |
| **all** | 18 | 39 | 1 | 1 | 92 | 433 | 2 | 11 | 53 | 61 | 2137 | 2332 | 5180 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 517 | 6 | 0 | 53 | 0 | 329 | 905 |
| other | 0 | 0 | 4 | 48 | 0 | 310 | 362 |
| boundary | 17 | 208 | 2 | 129 | 0 | 1635 | 1991 |
| unknown | 0 | 131 | 0 | 121 | 0 | 1670 | 1922 |

Provable with Verus and not proven: 388.

## Quality of the ledger

Classes of shipped unsafe code: 4521 by machine (2516 of them unknown), 928 by reading, 46 after an attempted proof.

No safety condition is written: unsafe-block 1558, unsafe-extern 195, unsafe-fn 505, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3651, unsafe-extern 197, unsafe-fn 1645, unsafe-impl 10; 7122 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
