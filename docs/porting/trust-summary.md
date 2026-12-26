# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 4 | 65 | 279 | 69 | 283 |
| external-body | 297 | 36 | 58 | 333 | 355 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 66 | 1 | 1 | 67 | 67 |
| global-asm | 132 | 32 | 71 | 164 | 203 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 24 | 1 | 0 | 25 | 24 |
| tracked-assume-new | 62 | 6 | 9 | 68 | 71 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 2953 | 389 | 428 | 3342 | 3381 |
| unsafe-extern | 170 | 19 | 13 | 189 | 183 |
| unsafe-fn | 1366 | 215 | 81 | 1581 | 1447 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5200 | 765 | 940 | 5965 | 6140 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2953 | 389 | 428 | 3342 | 3381 |
| unsafe-extern | 170 | 19 | 13 | 189 | 183 |
| unsafe-fn | 1366 | 215 | 81 | 1581 | 1447 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4499 | 623 | 522 | 5122 | 5021 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 52 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 23 | 439 | 570 |
| partly | 0 | 2 | 0 | 0 | 9 | 0 | 0 | 2 | 0 | 0 | 185 | 136 | 334 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 3 | 0 | 0 | 24 | 59 | 0 | 4 | 2 | 2 | 138 | 133 | 369 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 8 | 0 | 1 | 1 | 39 | 350 | 2 | 3 | 55 | 59 | 1666 | 1659 | 3843 |
| **all** | 64 | 39 | 1 | 1 | 91 | 415 | 2 | 10 | 57 | 61 | 2014 | 2367 | 5122 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 547 | 6 | 0 | 54 | 0 | 318 | 925 |
| other | 0 | 0 | 4 | 48 | 0 | 302 | 354 |
| boundary | 23 | 192 | 2 | 134 | 0 | 1514 | 1865 |
| unknown | 0 | 136 | 0 | 133 | 0 | 1709 | 1978 |

Provable with Verus and not proven: 378.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 107 | 32 | 0 | 0 | 22 | 5 | 0 | 1 | 0 | 0 | 23 | 380 | 570 |
| partly | 5 | 2 | 0 | 0 | 9 | 0 | 0 | 2 | 0 | 0 | 172 | 136 | 326 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 3 | 0 | 0 | 39 | 61 | 0 | 4 | 18 | 2 | 139 | 107 | 377 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 36 | 280 | 2 | 2 | 36 | 59 | 1745 | 1571 | 3742 |
| **all** | 125 | 39 | 1 | 1 | 107 | 347 | 2 | 9 | 54 | 61 | 2081 | 2194 | 5021 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 547 | 11 | 0 | 71 | 0 | 299 | 928 |
| other | 0 | 0 | 4 | 64 | 0 | 222 | 290 |
| boundary | 23 | 179 | 2 | 135 | 0 | 1603 | 1942 |
| unknown | 0 | 136 | 0 | 107 | 0 | 1618 | 1861 |

Provable with Verus and not proven: 381.

## Quality of the ledger

Classes of shipped unsafe code: 4476 by machine (2456 of them unknown), 1122 by reading, 46 after an attempted proof.

No safety condition is written: unsafe-block 1589, unsafe-extern 200, unsafe-fn 507, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1576, function type 60, unsafe-block 3778, unsafe-extern 202, unsafe-fn 1662, unsafe-impl 10; 7288 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
