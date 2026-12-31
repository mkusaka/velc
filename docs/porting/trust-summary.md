# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 65 | 280 | 70 | 285 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 513 | 17 | 12 | 530 | 525 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 52 | 0 | 0 | 52 | 52 |
| global-asm | 137 | 23 | 72 | 160 | 209 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 45 | 0 | 0 | 45 | 45 |
| tracked-assume-new | 165 | 0 | 1 | 165 | 166 |
| unchecked-attribute | 297 | 0 | 0 | 297 | 297 |
| unsafe-block | 2958 | 178 | 311 | 3136 | 3269 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1606 | 96 | 68 | 1702 | 1674 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5954 | 391 | 750 | 6345 | 6704 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2958 | 178 | 311 | 3136 | 3269 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1606 | 96 | 68 | 1702 | 1674 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4736 | 285 | 385 | 5021 | 5121 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; ghost, no-decreases: 1; ghost, unchecked-attribute: 1; ghost, unsafe-block: 2; ghost, unsafe-fn: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 439 | 33 | 0 | 1 | 26 | 55 | 0 | 0 | 27 | 2 | 2 | 6 | 494 | 19 | 1104 |
| partly | 5 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 11 | 4 | 0 | 159 | 8 | 200 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 2 | 27 | 85 | 0 | 0 | 9 | 13 | 1 | 5 | 322 | 0 | 471 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 0 | 16 | 489 | 38 | 2 | 37 | 196 | 132 | 2 | 2256 | 71 | 3241 |
| **all** | 451 | 37 | 1 | 3 | 72 | 637 | 38 | 2 | 75 | 222 | 139 | 13 | 3233 | 98 | 5021 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 586 | 11 | 0 | 48 | 0 | 133 | 778 |
| other | 4 | 13 | 3 | 84 | 0 | 731 | 835 |
| boundary | 514 | 168 | 2 | 339 | 0 | 2299 | 3322 |
| unknown | 0 | 8 | 0 | 0 | 0 | 78 | 86 |

Provable with Verus and not proven: 192.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 413 | 33 | 0 | 1 | 26 | 55 | 0 | 0 | 27 | 2 | 2 | 6 | 496 | 18 | 1079 |
| partly | 5 | 1 | 0 | 0 | 2 | 9 | 0 | 0 | 2 | 11 | 4 | 0 | 161 | 8 | 203 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 2 | 27 | 85 | 0 | 0 | 9 | 13 | 1 | 5 | 315 | 0 | 464 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 0 | 22 | 498 | 38 | 2 | 37 | 196 | 132 | 2 | 2371 | 71 | 3370 |
| **all** | 424 | 37 | 1 | 3 | 78 | 647 | 38 | 2 | 75 | 222 | 139 | 13 | 3345 | 97 | 5121 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 558 | 11 | 0 | 48 | 0 | 121 | 738 |
| other | 4 | 14 | 3 | 84 | 0 | 747 | 852 |
| boundary | 517 | 170 | 2 | 332 | 0 | 2424 | 3445 |
| unknown | 0 | 8 | 0 | 0 | 0 | 78 | 86 |

Provable with Verus and not proven: 180.

## Quality of the ledger

Classes of shipped unsafe code: 1715 by machine (98 of them unknown), 3641 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 972, unsafe-extern 177, unsafe-fn 378, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1585, function type 56, unsafe-block 3457, unsafe-extern 179, unsafe-fn 1771, unsafe-impl 10; 7058 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1303 | 0 | 0 | 0 | 0 | 0 | 1303 | 810 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 45 |
| pbt | 419 | 0 | 0 | 0 | 0 | 126 | 545 | 954 |
