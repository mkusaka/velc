# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 69 | 286 | 74 | 291 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 528 | 25 | 17 | 553 | 545 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 52 | 0 | 0 | 52 | 52 |
| global-asm | 137 | 23 | 72 | 160 | 209 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 45 | 0 | 0 | 45 | 45 |
| tracked-assume-new | 166 | 0 | 1 | 166 | 167 |
| unchecked-attribute | 353 | 14 | 11 | 367 | 364 |
| unsafe-block | 2962 | 185 | 310 | 3147 | 3272 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1608 | 99 | 72 | 1707 | 1680 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 6032 | 427 | 775 | 6459 | 6807 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2962 | 185 | 310 | 3147 | 3272 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1608 | 99 | 72 | 1707 | 1680 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4742 | 295 | 388 | 5037 | 5130 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; ghost, no-decreases: 1; ghost, unchecked-attribute: 1; ghost, unsafe-block: 2; ghost, unsafe-fn: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 457 | 33 | 0 | 1 | 26 | 55 | 0 | 0 | 27 | 2 | 2 | 6 | 506 | 19 | 1134 |
| partly | 5 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 11 | 4 | 0 | 159 | 8 | 200 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 2 | 29 | 85 | 0 | 0 | 9 | 13 | 2 | 5 | 325 | 0 | 477 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 0 | 16 | 488 | 38 | 2 | 37 | 196 | 132 | 2 | 2237 | 71 | 3221 |
| **all** | 469 | 37 | 1 | 3 | 74 | 636 | 38 | 2 | 75 | 222 | 140 | 13 | 3229 | 98 | 5037 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 604 | 11 | 0 | 48 | 0 | 132 | 795 |
| other | 4 | 13 | 3 | 85 | 0 | 731 | 836 |
| boundary | 526 | 168 | 2 | 344 | 0 | 2280 | 3320 |
| unknown | 0 | 8 | 0 | 0 | 0 | 78 | 86 |

Provable with Verus and not proven: 191.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 431 | 33 | 0 | 1 | 26 | 55 | 0 | 0 | 27 | 2 | 2 | 6 | 511 | 20 | 1114 |
| partly | 5 | 1 | 0 | 0 | 2 | 9 | 0 | 0 | 2 | 11 | 4 | 0 | 161 | 8 | 203 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 2 | 29 | 85 | 0 | 0 | 9 | 13 | 2 | 5 | 320 | 1 | 473 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 0 | 22 | 497 | 38 | 2 | 37 | 196 | 132 | 2 | 2336 | 72 | 3335 |
| **all** | 442 | 37 | 1 | 3 | 80 | 646 | 38 | 2 | 75 | 222 | 140 | 13 | 3330 | 101 | 5130 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 578 | 11 | 0 | 48 | 0 | 120 | 757 |
| other | 4 | 14 | 3 | 85 | 0 | 747 | 853 |
| boundary | 532 | 170 | 2 | 339 | 0 | 2389 | 3432 |
| unknown | 0 | 8 | 0 | 1 | 0 | 79 | 88 |

Provable with Verus and not proven: 179.

## Quality of the ledger

Classes of shipped unsafe code: 1709 by machine (102 of them unknown), 3666 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 962, unsafe-extern 177, unsafe-fn 371, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1637, function type 56, unsafe-block 3467, unsafe-extern 179, unsafe-fn 1780, unsafe-impl 10; 7129 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1303 | 0 | 0 | 0 | 0 | 0 | 1303 | 811 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 45 |
| pbt | 419 | 0 | 0 | 0 | 0 | 154 | 573 | 954 |
