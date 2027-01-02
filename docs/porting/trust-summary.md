# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 7 | 68 | 283 | 75 | 290 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 531 | 32 | 21 | 563 | 552 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 38 | 0 | 0 | 38 | 38 |
| global-asm | 137 | 23 | 73 | 160 | 210 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 45 | 0 | 0 | 45 | 45 |
| tracked-assume-new | 148 | 0 | 1 | 148 | 149 |
| unchecked-attribute | 386 | 18 | 12 | 404 | 398 |
| unsafe-block | 2953 | 185 | 325 | 3138 | 3278 |
| unsafe-extern | 162 | 11 | 7 | 173 | 169 |
| unsafe-fn | 1608 | 96 | 80 | 1704 | 1688 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 6029 | 434 | 802 | 6463 | 6831 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2953 | 185 | 325 | 3138 | 3278 |
| unsafe-extern | 162 | 11 | 7 | 173 | 169 |
| unsafe-fn | 1608 | 96 | 80 | 1704 | 1688 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4733 | 292 | 412 | 5025 | 5145 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; ghost, no-decreases: 1; ghost, unchecked-attribute: 1; ghost, unsafe-block: 14; ghost, unsafe-fn: 4; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 497 | 33 | 0 | 1 | 27 | 55 | 0 | 0 | 27 | 2 | 2 | 6 | 513 | 23 | 1186 |
| partly | 6 | 1 | 0 | 0 | 1 | 7 | 0 | 0 | 2 | 11 | 4 | 0 | 161 | 8 | 201 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 5 | 1 | 0 | 2 | 29 | 85 | 0 | 0 | 9 | 13 | 2 | 5 | 326 | 2 | 479 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 0 | 17 | 489 | 38 | 2 | 36 | 197 | 131 | 2 | 2164 | 76 | 3154 |
| **all** | 509 | 37 | 1 | 3 | 75 | 636 | 38 | 2 | 74 | 223 | 139 | 13 | 3166 | 109 | 5025 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 654 | 11 | 0 | 47 | 0 | 132 | 844 |
| other | 4 | 13 | 3 | 83 | 0 | 733 | 836 |
| boundary | 528 | 169 | 2 | 347 | 0 | 2207 | 3253 |
| unknown | 0 | 8 | 0 | 2 | 0 | 82 | 92 |

Provable with Verus and not proven: 190.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 465 | 33 | 0 | 1 | 27 | 55 | 0 | 0 | 27 | 2 | 2 | 6 | 517 | 24 | 1159 |
| partly | 6 | 1 | 0 | 0 | 1 | 8 | 0 | 0 | 2 | 11 | 4 | 0 | 160 | 8 | 201 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 5 | 1 | 0 | 2 | 29 | 85 | 0 | 0 | 9 | 13 | 2 | 5 | 323 | 3 | 477 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 0 | 23 | 500 | 38 | 2 | 36 | 197 | 131 | 2 | 2296 | 77 | 3303 |
| **all** | 476 | 37 | 1 | 3 | 81 | 648 | 38 | 2 | 74 | 223 | 139 | 13 | 3298 | 112 | 5145 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 622 | 10 | 0 | 47 | 0 | 120 | 799 |
| other | 4 | 15 | 3 | 83 | 0 | 752 | 857 |
| boundary | 533 | 168 | 2 | 344 | 0 | 2348 | 3395 |
| unknown | 0 | 8 | 0 | 3 | 0 | 83 | 94 |

Provable with Verus and not proven: 177.

## Quality of the ledger

Classes of shipped unsafe code: 1693 by machine (114 of them unknown), 3694 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 951, unsafe-extern 178, unsafe-fn 352, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1640, function type 56, unsafe-block 3485, unsafe-extern 180, unsafe-fn 1788, unsafe-impl 10; 7159 in all.

Rust files in no unit: none.

Assembly files: 68. 64 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1303 | 0 | 0 | 0 | 0 | 0 | 1303 | 810 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 45 |
| pbt | 425 | 0 | 0 | 0 | 0 | 162 | 587 | 969 |
