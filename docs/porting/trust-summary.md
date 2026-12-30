# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 65 | 280 | 70 | 285 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 499 | 17 | 12 | 516 | 511 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 76 | 0 | 0 | 76 | 76 |
| global-asm | 136 | 23 | 71 | 159 | 207 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 44 | 0 | 0 | 44 | 44 |
| tracked-assume-new | 187 | 0 | 1 | 187 | 188 |
| unchecked-attribute | 244 | 0 | 0 | 244 | 244 |
| unsafe-block | 2945 | 178 | 310 | 3123 | 3255 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1593 | 97 | 69 | 1690 | 1662 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5905 | 392 | 749 | 6297 | 6654 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2945 | 178 | 310 | 3123 | 3255 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1593 | 97 | 69 | 1690 | 1662 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4710 | 286 | 385 | 4996 | 5095 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 434 | 33 | 0 | 0 | 26 | 55 | 0 | 0 | 27 | 1 | 2 | 6 | 424 | 2 | 1010 |
| partly | 5 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 8 | 4 | 0 | 158 | 0 | 188 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 0 | 27 | 83 | 0 | 0 | 9 | 12 | 1 | 5 | 317 | 0 | 461 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 1 | 15 | 494 | 38 | 2 | 37 | 196 | 132 | 2 | 2344 | 69 | 3332 |
| **all** | 446 | 37 | 1 | 1 | 71 | 640 | 38 | 2 | 75 | 217 | 139 | 13 | 3245 | 71 | 4996 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 564 | 11 | 0 | 48 | 0 | 135 | 758 |
| other | 3 | 12 | 3 | 85 | 0 | 736 | 839 |
| boundary | 443 | 165 | 2 | 328 | 0 | 2385 | 3323 |
| unknown | 0 | 0 | 0 | 0 | 0 | 76 | 76 |

Provable with Verus and not proven: 194.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 406 | 33 | 0 | 0 | 26 | 55 | 0 | 0 | 27 | 1 | 2 | 6 | 426 | 2 | 984 |
| partly | 5 | 1 | 0 | 0 | 2 | 9 | 0 | 0 | 2 | 8 | 4 | 0 | 160 | 0 | 191 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 0 | 27 | 83 | 0 | 0 | 9 | 12 | 1 | 5 | 310 | 0 | 454 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 1 | 21 | 503 | 38 | 2 | 37 | 196 | 132 | 2 | 2459 | 69 | 3461 |
| **all** | 417 | 37 | 1 | 1 | 77 | 650 | 38 | 2 | 75 | 217 | 139 | 13 | 3357 | 71 | 5095 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 535 | 11 | 0 | 48 | 0 | 123 | 717 |
| other | 3 | 13 | 3 | 85 | 0 | 752 | 856 |
| boundary | 446 | 167 | 2 | 321 | 0 | 2510 | 3446 |
| unknown | 0 | 0 | 0 | 0 | 0 | 76 | 76 |

Provable with Verus and not proven: 182.

## Quality of the ledger

Classes of shipped unsafe code: 1726 by machine (71 of them unknown), 3605 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 971, unsafe-extern 177, unsafe-fn 385, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1582, function type 56, unsafe-block 3441, unsafe-extern 179, unsafe-fn 1759, unsafe-impl 10; 7027 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1293 | 0 | 0 | 0 | 0 | 0 | 1293 | 804 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 48 |
| pbt | 407 | 0 | 0 | 0 | 0 | 123 | 530 | 928 |
