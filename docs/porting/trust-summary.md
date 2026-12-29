# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 65 | 278 | 70 | 283 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 497 | 20 | 12 | 517 | 509 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 86 | 0 | 0 | 86 | 86 |
| global-asm | 130 | 23 | 71 | 153 | 201 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 44 | 0 | 0 | 44 | 44 |
| tracked-assume-new | 203 | 0 | 1 | 203 | 204 |
| unchecked-attribute | 109 | 0 | 0 | 109 | 109 |
| unsafe-block | 2901 | 191 | 298 | 3092 | 3199 |
| unsafe-extern | 164 | 11 | 6 | 175 | 170 |
| unsafe-fn | 1583 | 108 | 70 | 1691 | 1653 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5736 | 419 | 736 | 6155 | 6472 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2901 | 191 | 298 | 3092 | 3199 |
| unsafe-extern | 164 | 11 | 6 | 175 | 170 |
| unsafe-fn | 1583 | 108 | 70 | 1691 | 1653 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4658 | 310 | 374 | 4968 | 5032 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 411 | 33 | 0 | 0 | 26 | 53 | 0 | 0 | 28 | 1 | 2 | 6 | 359 | 0 | 919 |
| partly | 5 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 0 | 2 | 0 | 143 | 0 | 163 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 81 | 0 | 0 | 9 | 10 | 1 | 6 | 318 | 0 | 458 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 1 | 22 | 490 | 38 | 2 | 34 | 195 | 128 | 2 | 2497 | 11 | 3422 |
| **all** | 423 | 37 | 1 | 1 | 77 | 633 | 38 | 2 | 73 | 206 | 133 | 14 | 3319 | 11 | 4968 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 531 | 11 | 0 | 48 | 0 | 139 | 729 |
| other | 3 | 4 | 4 | 81 | 0 | 734 | 826 |
| boundary | 385 | 148 | 2 | 329 | 0 | 2537 | 3401 |
| unknown | 0 | 0 | 0 | 0 | 0 | 12 | 12 |

Provable with Verus and not proven: 198.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 359 | 33 | 0 | 0 | 26 | 53 | 0 | 0 | 28 | 1 | 2 | 6 | 361 | 0 | 869 |
| partly | 5 | 1 | 0 | 0 | 2 | 9 | 0 | 0 | 2 | 0 | 2 | 0 | 145 | 0 | 166 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 81 | 0 | 0 | 9 | 10 | 1 | 6 | 305 | 0 | 445 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 1 | 28 | 499 | 38 | 2 | 34 | 195 | 128 | 2 | 2607 | 11 | 3546 |
| **all** | 370 | 37 | 1 | 1 | 83 | 643 | 38 | 2 | 73 | 206 | 133 | 14 | 3420 | 11 | 5032 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 478 | 11 | 0 | 48 | 0 | 127 | 664 |
| other | 3 | 5 | 4 | 81 | 0 | 750 | 843 |
| boundary | 388 | 150 | 2 | 316 | 0 | 2657 | 3513 |
| unknown | 0 | 0 | 0 | 0 | 0 | 12 | 12 |

Provable with Verus and not proven: 186.

## Quality of the ledger

Classes of shipped unsafe code: 1752 by machine (11 of them unknown), 3539 by reading, 51 after an attempted proof.

No safety condition is written: unsafe-block 989, unsafe-extern 179, unsafe-fn 396, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1552, function type 56, unsafe-block 3398, unsafe-extern 181, unsafe-fn 1761, unsafe-impl 10; 6958 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1295 | 0 | 0 | 0 | 0 | 0 | 1295 | 800 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 48 |
| pbt | 409 | 0 | 0 | 0 | 0 | 123 | 532 | 927 |
