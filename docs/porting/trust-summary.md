# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 65 | 280 | 70 | 285 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 498 | 17 | 12 | 515 | 510 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 79 | 0 | 0 | 79 | 79 |
| global-asm | 134 | 23 | 71 | 157 | 205 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 44 | 0 | 0 | 44 | 44 |
| tracked-assume-new | 193 | 0 | 1 | 193 | 194 |
| unchecked-attribute | 236 | 0 | 0 | 236 | 236 |
| unsafe-block | 2918 | 178 | 304 | 3096 | 3222 |
| unsafe-extern | 161 | 11 | 6 | 172 | 167 |
| unsafe-fn | 1587 | 98 | 69 | 1685 | 1656 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5869 | 393 | 743 | 6262 | 6612 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2918 | 178 | 304 | 3096 | 3222 |
| unsafe-extern | 161 | 11 | 6 | 172 | 167 |
| unsafe-fn | 1587 | 98 | 69 | 1685 | 1656 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4676 | 287 | 379 | 4963 | 5055 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 419 | 33 | 0 | 0 | 26 | 53 | 0 | 0 | 26 | 1 | 2 | 6 | 414 | 2 | 982 |
| partly | 9 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 0 | 4 | 0 | 151 | 0 | 177 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 81 | 0 | 0 | 9 | 10 | 1 | 5 | 319 | 0 | 458 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 1 | 15 | 484 | 38 | 2 | 37 | 196 | 132 | 2 | 2362 | 69 | 3340 |
| **all** | 435 | 37 | 1 | 1 | 70 | 627 | 38 | 2 | 74 | 207 | 139 | 13 | 3248 | 71 | 4963 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 547 | 15 | 0 | 47 | 0 | 135 | 744 |
| other | 3 | 4 | 4 | 81 | 0 | 725 | 817 |
| boundary | 432 | 158 | 2 | 330 | 0 | 2404 | 3326 |
| unknown | 0 | 0 | 0 | 0 | 0 | 76 | 76 |

Provable with Verus and not proven: 197.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 385 | 33 | 0 | 0 | 26 | 53 | 0 | 0 | 26 | 1 | 2 | 6 | 416 | 2 | 950 |
| partly | 8 | 1 | 0 | 0 | 2 | 9 | 0 | 0 | 2 | 0 | 4 | 0 | 153 | 0 | 179 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 81 | 0 | 0 | 9 | 10 | 1 | 5 | 312 | 0 | 451 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 1 | 21 | 493 | 38 | 2 | 37 | 196 | 132 | 2 | 2477 | 69 | 3469 |
| **all** | 399 | 37 | 1 | 1 | 76 | 637 | 38 | 2 | 74 | 207 | 139 | 13 | 3360 | 71 | 5055 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 512 | 14 | 0 | 47 | 0 | 123 | 696 |
| other | 3 | 5 | 4 | 81 | 0 | 741 | 834 |
| boundary | 435 | 160 | 2 | 323 | 0 | 2529 | 3449 |
| unknown | 0 | 0 | 0 | 0 | 0 | 76 | 76 |

Provable with Verus and not proven: 184.

## Quality of the ledger

Classes of shipped unsafe code: 1731 by machine (71 of them unknown), 3560 by reading, 51 after an attempted proof.

No safety condition is written: unsafe-block 975, unsafe-extern 176, unsafe-fn 388, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1578, function type 56, unsafe-block 3408, unsafe-extern 178, unsafe-fn 1754, unsafe-impl 10; 6984 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1295 | 0 | 0 | 0 | 0 | 0 | 1295 | 801 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 48 |
| pbt | 407 | 0 | 0 | 0 | 0 | 123 | 530 | 926 |
