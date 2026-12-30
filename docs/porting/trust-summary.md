# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 65 | 280 | 70 | 285 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 497 | 17 | 12 | 514 | 509 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 79 | 0 | 0 | 79 | 79 |
| global-asm | 136 | 23 | 71 | 159 | 207 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 44 | 0 | 0 | 44 | 44 |
| tracked-assume-new | 192 | 0 | 1 | 192 | 193 |
| unchecked-attribute | 240 | 0 | 0 | 240 | 240 |
| unsafe-block | 2930 | 178 | 304 | 3108 | 3234 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1587 | 98 | 69 | 1685 | 1656 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5886 | 393 | 743 | 6279 | 6629 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2930 | 178 | 304 | 3108 | 3234 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1587 | 98 | 69 | 1685 | 1656 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4689 | 287 | 379 | 4976 | 5068 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 432 | 33 | 0 | 0 | 26 | 53 | 0 | 0 | 26 | 1 | 2 | 6 | 417 | 2 | 998 |
| partly | 5 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 0 | 4 | 0 | 153 | 0 | 175 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 83 | 0 | 0 | 9 | 10 | 1 | 5 | 317 | 0 | 458 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 1 | 15 | 494 | 38 | 2 | 37 | 196 | 132 | 2 | 2352 | 69 | 3340 |
| **all** | 444 | 37 | 1 | 1 | 70 | 638 | 38 | 2 | 74 | 207 | 139 | 13 | 3241 | 71 | 4976 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 560 | 11 | 0 | 47 | 0 | 135 | 753 |
| other | 3 | 4 | 3 | 83 | 0 | 736 | 829 |
| boundary | 435 | 160 | 2 | 328 | 0 | 2393 | 3318 |
| unknown | 0 | 0 | 0 | 0 | 0 | 76 | 76 |

Provable with Verus and not proven: 193.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 397 | 33 | 0 | 0 | 26 | 53 | 0 | 0 | 26 | 1 | 2 | 6 | 419 | 2 | 965 |
| partly | 5 | 1 | 0 | 0 | 2 | 9 | 0 | 0 | 2 | 0 | 4 | 0 | 155 | 0 | 178 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 83 | 0 | 0 | 9 | 10 | 1 | 5 | 310 | 0 | 451 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 1 | 21 | 503 | 38 | 2 | 37 | 196 | 132 | 2 | 2467 | 69 | 3469 |
| **all** | 408 | 37 | 1 | 1 | 76 | 648 | 38 | 2 | 74 | 207 | 139 | 13 | 3353 | 71 | 5068 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 524 | 11 | 0 | 47 | 0 | 123 | 705 |
| other | 3 | 5 | 3 | 83 | 0 | 752 | 846 |
| boundary | 438 | 162 | 2 | 321 | 0 | 2518 | 3441 |
| unknown | 0 | 0 | 0 | 0 | 0 | 76 | 76 |

Provable with Verus and not proven: 181.

## Quality of the ledger

Classes of shipped unsafe code: 1730 by machine (71 of them unknown), 3575 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 972, unsafe-extern 177, unsafe-fn 386, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1582, function type 56, unsafe-block 3420, unsafe-extern 179, unsafe-fn 1754, unsafe-impl 10; 7001 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1298 | 0 | 0 | 0 | 0 | 0 | 1298 | 802 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 48 |
| pbt | 406 | 0 | 0 | 0 | 0 | 123 | 529 | 925 |
