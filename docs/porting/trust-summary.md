# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 66 | 280 | 71 | 285 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 513 | 17 | 12 | 530 | 525 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 52 | 0 | 0 | 52 | 52 |
| global-asm | 137 | 23 | 72 | 160 | 209 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 45 | 0 | 0 | 45 | 45 |
| tracked-assume-new | 166 | 0 | 1 | 166 | 167 |
| unchecked-attribute | 308 | 0 | 0 | 308 | 308 |
| unsafe-block | 2960 | 179 | 311 | 3139 | 3271 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1610 | 96 | 68 | 1706 | 1678 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5972 | 393 | 750 | 6365 | 6722 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2960 | 179 | 311 | 3139 | 3271 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1610 | 96 | 68 | 1706 | 1678 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4742 | 286 | 385 | 5028 | 5127 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; ghost, no-decreases: 1; ghost, unchecked-attribute: 1; ghost, unsafe-block: 2; ghost, unsafe-fn: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 454 | 33 | 0 | 1 | 26 | 55 | 0 | 0 | 27 | 2 | 2 | 6 | 504 | 19 | 1129 |
| partly | 5 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 11 | 4 | 0 | 159 | 8 | 200 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 2 | 27 | 85 | 0 | 0 | 9 | 13 | 1 | 5 | 322 | 0 | 471 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 0 | 16 | 488 | 38 | 2 | 37 | 196 | 132 | 2 | 2239 | 71 | 3223 |
| **all** | 466 | 37 | 1 | 3 | 72 | 636 | 38 | 2 | 75 | 222 | 139 | 13 | 3226 | 98 | 5028 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 601 | 11 | 0 | 48 | 0 | 132 | 792 |
| other | 4 | 13 | 3 | 84 | 0 | 731 | 835 |
| boundary | 524 | 168 | 2 | 339 | 0 | 2282 | 3315 |
| unknown | 0 | 8 | 0 | 0 | 0 | 78 | 86 |

Provable with Verus and not proven: 191.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 428 | 33 | 0 | 1 | 26 | 55 | 0 | 0 | 27 | 2 | 2 | 6 | 506 | 18 | 1104 |
| partly | 5 | 1 | 0 | 0 | 2 | 9 | 0 | 0 | 2 | 11 | 4 | 0 | 161 | 8 | 203 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 2 | 27 | 85 | 0 | 0 | 9 | 13 | 1 | 5 | 315 | 0 | 464 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 0 | 22 | 497 | 38 | 2 | 37 | 196 | 132 | 2 | 2353 | 71 | 3351 |
| **all** | 439 | 37 | 1 | 3 | 78 | 646 | 38 | 2 | 75 | 222 | 139 | 13 | 3337 | 97 | 5127 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 573 | 11 | 0 | 48 | 0 | 120 | 752 |
| other | 4 | 14 | 3 | 84 | 0 | 747 | 852 |
| boundary | 527 | 170 | 2 | 332 | 0 | 2406 | 3437 |
| unknown | 0 | 8 | 0 | 0 | 0 | 78 | 86 |

Provable with Verus and not proven: 179.

## Quality of the ledger

Classes of shipped unsafe code: 1705 by machine (98 of them unknown), 3658 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 964, unsafe-extern 177, unsafe-fn 371, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1585, function type 56, unsafe-block 3460, unsafe-extern 179, unsafe-fn 1775, unsafe-impl 10; 7065 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1303 | 0 | 0 | 0 | 0 | 0 | 1303 | 810 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 45 |
| pbt | 419 | 0 | 0 | 0 | 0 | 126 | 545 | 954 |
