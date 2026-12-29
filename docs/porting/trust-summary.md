# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 65 | 278 | 70 | 283 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 496 | 20 | 12 | 516 | 508 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 86 | 0 | 0 | 86 | 86 |
| global-asm | 132 | 23 | 71 | 155 | 203 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 44 | 0 | 0 | 44 | 44 |
| tracked-assume-new | 203 | 0 | 1 | 203 | 204 |
| unchecked-attribute | 143 | 0 | 0 | 143 | 143 |
| unsafe-block | 2910 | 191 | 298 | 3101 | 3208 |
| unsafe-extern | 159 | 11 | 6 | 170 | 165 |
| unsafe-fn | 1593 | 108 | 70 | 1701 | 1663 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5785 | 419 | 736 | 6204 | 6521 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2910 | 191 | 298 | 3101 | 3208 |
| unsafe-extern | 159 | 11 | 6 | 170 | 165 |
| unsafe-fn | 1593 | 108 | 70 | 1701 | 1663 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4672 | 310 | 374 | 4982 | 5046 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 411 | 33 | 0 | 0 | 26 | 53 | 0 | 0 | 28 | 1 | 2 | 6 | 359 | 0 | 919 |
| partly | 5 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 0 | 2 | 0 | 143 | 0 | 163 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 81 | 0 | 0 | 9 | 10 | 1 | 5 | 318 | 0 | 457 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 1 | 22 | 490 | 38 | 2 | 34 | 200 | 128 | 2 | 2507 | 11 | 3437 |
| **all** | 423 | 37 | 1 | 1 | 77 | 633 | 38 | 2 | 73 | 211 | 133 | 13 | 3329 | 11 | 4982 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 531 | 11 | 0 | 47 | 0 | 140 | 729 |
| other | 3 | 4 | 4 | 81 | 0 | 729 | 821 |
| boundary | 385 | 148 | 2 | 329 | 0 | 2557 | 3421 |
| unknown | 0 | 0 | 0 | 0 | 0 | 11 | 11 |

Provable with Verus and not proven: 198.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 359 | 33 | 0 | 0 | 26 | 53 | 0 | 0 | 28 | 1 | 2 | 6 | 361 | 0 | 869 |
| partly | 5 | 1 | 0 | 0 | 2 | 9 | 0 | 0 | 2 | 0 | 2 | 0 | 145 | 0 | 166 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 81 | 0 | 0 | 9 | 10 | 1 | 5 | 305 | 0 | 444 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 1 | 28 | 499 | 38 | 2 | 34 | 200 | 128 | 2 | 2617 | 11 | 3561 |
| **all** | 370 | 37 | 1 | 1 | 83 | 643 | 38 | 2 | 73 | 211 | 133 | 13 | 3430 | 11 | 5046 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 478 | 11 | 0 | 47 | 0 | 128 | 664 |
| other | 3 | 5 | 4 | 81 | 0 | 745 | 838 |
| boundary | 388 | 150 | 2 | 316 | 0 | 2677 | 3533 |
| unknown | 0 | 0 | 0 | 0 | 0 | 11 | 11 |

Provable with Verus and not proven: 186.

## Quality of the ledger

Classes of shipped unsafe code: 1734 by machine (11 of them unknown), 3571 by reading, 51 after an attempted proof.

No safety condition is written: unsafe-block 982, unsafe-extern 174, unsafe-fn 392, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1551, function type 56, unsafe-block 3407, unsafe-extern 176, unsafe-fn 1771, unsafe-impl 10; 6971 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1295 | 0 | 0 | 0 | 0 | 0 | 1295 | 800 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 48 |
| pbt | 408 | 0 | 0 | 0 | 0 | 123 | 531 | 925 |
