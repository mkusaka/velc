# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 67 | 286 | 72 | 291 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 526 | 23 | 16 | 549 | 542 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 52 | 0 | 0 | 52 | 52 |
| global-asm | 137 | 23 | 72 | 160 | 209 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 45 | 0 | 0 | 45 | 45 |
| tracked-assume-new | 166 | 0 | 1 | 166 | 167 |
| unchecked-attribute | 324 | 8 | 10 | 332 | 334 |
| unsafe-block | 2962 | 182 | 308 | 3144 | 3270 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1609 | 98 | 70 | 1707 | 1679 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 6002 | 413 | 769 | 6415 | 6771 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2962 | 182 | 308 | 3144 | 3270 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1609 | 98 | 70 | 1707 | 1679 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4743 | 291 | 384 | 5034 | 5127 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; ghost, no-decreases: 1; ghost, unchecked-attribute: 1; ghost, unsafe-block: 2; ghost, unsafe-fn: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 456 | 33 | 0 | 1 | 26 | 55 | 0 | 0 | 27 | 2 | 2 | 6 | 506 | 19 | 1133 |
| partly | 5 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 11 | 4 | 0 | 159 | 8 | 200 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 2 | 29 | 85 | 0 | 0 | 9 | 13 | 2 | 5 | 322 | 0 | 474 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 0 | 16 | 488 | 38 | 2 | 37 | 196 | 132 | 2 | 2238 | 71 | 3222 |
| **all** | 468 | 37 | 1 | 3 | 74 | 636 | 38 | 2 | 75 | 222 | 140 | 13 | 3227 | 98 | 5034 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 603 | 11 | 0 | 48 | 0 | 132 | 794 |
| other | 4 | 13 | 3 | 85 | 0 | 731 | 836 |
| boundary | 526 | 168 | 2 | 341 | 0 | 2281 | 3318 |
| unknown | 0 | 8 | 0 | 0 | 0 | 78 | 86 |

Provable with Verus and not proven: 191.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 430 | 33 | 0 | 1 | 26 | 55 | 0 | 0 | 27 | 2 | 2 | 6 | 510 | 18 | 1110 |
| partly | 5 | 1 | 0 | 0 | 2 | 9 | 0 | 0 | 2 | 11 | 4 | 0 | 161 | 8 | 203 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 2 | 29 | 85 | 0 | 0 | 9 | 13 | 2 | 5 | 319 | 0 | 471 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 0 | 22 | 497 | 38 | 2 | 37 | 196 | 132 | 2 | 2340 | 71 | 3338 |
| **all** | 441 | 37 | 1 | 3 | 80 | 646 | 38 | 2 | 75 | 222 | 140 | 13 | 3332 | 97 | 5127 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 575 | 11 | 0 | 48 | 0 | 120 | 754 |
| other | 4 | 14 | 3 | 85 | 0 | 747 | 853 |
| boundary | 531 | 170 | 2 | 338 | 0 | 2393 | 3434 |
| unknown | 0 | 8 | 0 | 0 | 0 | 78 | 86 |

Provable with Verus and not proven: 179.

## Quality of the ledger

Classes of shipped unsafe code: 1703 by machine (98 of them unknown), 3665 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 962, unsafe-extern 177, unsafe-fn 371, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1608, function type 56, unsafe-block 3462, unsafe-extern 179, unsafe-fn 1778, unsafe-impl 10; 7093 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1303 | 0 | 0 | 0 | 0 | 0 | 1303 | 810 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 45 |
| pbt | 419 | 0 | 0 | 0 | 0 | 149 | 568 | 954 |
