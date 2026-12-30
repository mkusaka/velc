# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 65 | 277 | 70 | 282 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 495 | 20 | 12 | 515 | 507 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 86 | 0 | 0 | 86 | 86 |
| global-asm | 136 | 23 | 71 | 159 | 207 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 44 | 0 | 0 | 44 | 44 |
| tracked-assume-new | 199 | 0 | 1 | 199 | 200 |
| unchecked-attribute | 229 | 0 | 0 | 229 | 229 |
| unsafe-block | 2902 | 192 | 299 | 3094 | 3201 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1574 | 109 | 70 | 1683 | 1644 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5846 | 421 | 736 | 6267 | 6582 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2902 | 192 | 299 | 3094 | 3201 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1574 | 109 | 70 | 1683 | 1644 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4648 | 312 | 375 | 4960 | 5023 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 417 | 33 | 0 | 0 | 26 | 53 | 0 | 0 | 26 | 1 | 2 | 6 | 394 | 2 | 960 |
| partly | 9 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 0 | 4 | 0 | 152 | 0 | 178 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 81 | 0 | 0 | 9 | 10 | 1 | 5 | 319 | 0 | 458 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 1 | 15 | 485 | 38 | 2 | 37 | 196 | 132 | 2 | 2379 | 69 | 3358 |
| **all** | 433 | 37 | 1 | 1 | 70 | 628 | 38 | 2 | 74 | 207 | 139 | 13 | 3246 | 71 | 4960 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 545 | 15 | 0 | 47 | 0 | 135 | 742 |
| other | 3 | 4 | 4 | 81 | 0 | 727 | 819 |
| boundary | 412 | 159 | 2 | 330 | 0 | 2420 | 3323 |
| unknown | 0 | 0 | 0 | 0 | 0 | 76 | 76 |

Provable with Verus and not proven: 197.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 364 | 33 | 0 | 0 | 26 | 53 | 0 | 0 | 26 | 1 | 2 | 6 | 396 | 2 | 909 |
| partly | 8 | 1 | 0 | 0 | 2 | 9 | 0 | 0 | 2 | 0 | 4 | 0 | 154 | 0 | 180 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 81 | 0 | 0 | 9 | 10 | 1 | 5 | 306 | 0 | 445 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 1 | 21 | 494 | 38 | 2 | 37 | 196 | 132 | 2 | 2490 | 69 | 3483 |
| **all** | 378 | 37 | 1 | 1 | 76 | 638 | 38 | 2 | 74 | 207 | 139 | 13 | 3348 | 71 | 5023 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 491 | 14 | 0 | 47 | 0 | 123 | 675 |
| other | 3 | 5 | 4 | 81 | 0 | 743 | 836 |
| boundary | 415 | 161 | 2 | 317 | 0 | 2541 | 3436 |
| unknown | 0 | 0 | 0 | 0 | 0 | 76 | 76 |

Provable with Verus and not proven: 184.

## Quality of the ledger

Classes of shipped unsafe code: 1740 by machine (71 of them unknown), 3544 by reading, 51 after an attempted proof.

No safety condition is written: unsafe-block 974, unsafe-extern 177, unsafe-fn 385, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1582, function type 56, unsafe-block 3401, unsafe-extern 179, unsafe-fn 1753, unsafe-impl 10; 6981 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1295 | 0 | 0 | 0 | 0 | 0 | 1295 | 801 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 48 |
| pbt | 407 | 0 | 0 | 0 | 0 | 123 | 530 | 924 |
