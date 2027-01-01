# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 69 | 285 | 74 | 290 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 529 | 32 | 20 | 561 | 549 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 52 | 0 | 0 | 52 | 52 |
| global-asm | 137 | 23 | 73 | 160 | 210 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 45 | 0 | 0 | 45 | 45 |
| tracked-assume-new | 166 | 0 | 1 | 166 | 167 |
| unchecked-attribute | 359 | 18 | 12 | 377 | 371 |
| unsafe-block | 2962 | 188 | 317 | 3150 | 3279 |
| unsafe-extern | 162 | 11 | 7 | 173 | 169 |
| unsafe-fn | 1610 | 100 | 72 | 1710 | 1682 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 6041 | 442 | 787 | 6483 | 6828 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2962 | 188 | 317 | 3150 | 3279 |
| unsafe-extern | 162 | 11 | 7 | 173 | 169 |
| unsafe-fn | 1610 | 100 | 72 | 1710 | 1682 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4744 | 299 | 396 | 5043 | 5140 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; ghost, no-decreases: 1; ghost, unchecked-attribute: 1; ghost, unsafe-block: 2; ghost, unsafe-fn: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 463 | 33 | 0 | 1 | 26 | 55 | 0 | 0 | 27 | 2 | 2 | 6 | 504 | 19 | 1138 |
| partly | 5 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 11 | 4 | 0 | 162 | 8 | 203 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 5 | 1 | 0 | 2 | 29 | 85 | 0 | 0 | 9 | 13 | 2 | 5 | 326 | 2 | 479 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 0 | 16 | 489 | 38 | 2 | 36 | 197 | 132 | 2 | 2232 | 72 | 3218 |
| **all** | 474 | 37 | 1 | 3 | 74 | 637 | 38 | 2 | 74 | 223 | 140 | 13 | 3226 | 101 | 5043 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 610 | 11 | 0 | 47 | 0 | 132 | 800 |
| other | 4 | 13 | 3 | 83 | 0 | 733 | 836 |
| boundary | 524 | 171 | 2 | 347 | 0 | 2275 | 3319 |
| unknown | 0 | 8 | 0 | 2 | 0 | 78 | 88 |

Provable with Verus and not proven: 190.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 437 | 33 | 0 | 1 | 26 | 55 | 0 | 0 | 27 | 2 | 2 | 6 | 509 | 20 | 1118 |
| partly | 6 | 1 | 0 | 0 | 2 | 9 | 0 | 0 | 2 | 11 | 4 | 0 | 161 | 8 | 204 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 5 | 1 | 0 | 2 | 29 | 85 | 0 | 0 | 9 | 13 | 2 | 5 | 323 | 3 | 477 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 0 | 22 | 500 | 38 | 2 | 36 | 197 | 132 | 2 | 2334 | 72 | 3336 |
| **all** | 448 | 37 | 1 | 3 | 80 | 649 | 38 | 2 | 74 | 223 | 140 | 13 | 3329 | 103 | 5140 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 584 | 11 | 0 | 47 | 0 | 120 | 762 |
| other | 4 | 15 | 3 | 83 | 0 | 752 | 857 |
| boundary | 530 | 170 | 2 | 344 | 0 | 2386 | 3432 |
| unknown | 0 | 8 | 0 | 3 | 0 | 78 | 89 |

Provable with Verus and not proven: 178.

## Quality of the ledger

Classes of shipped unsafe code: 1716 by machine (105 of them unknown), 3673 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 964, unsafe-extern 178, unsafe-fn 370, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1640, function type 56, unsafe-block 3477, unsafe-extern 180, unsafe-fn 1783, unsafe-impl 10; 7146 in all.

Rust files in no unit: none.

Assembly files: 68. 64 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1303 | 0 | 0 | 0 | 0 | 0 | 1303 | 813 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 45 |
| pbt | 421 | 0 | 0 | 0 | 0 | 163 | 584 | 961 |
