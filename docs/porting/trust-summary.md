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
| global-asm | 134 | 23 | 71 | 157 | 205 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 44 | 0 | 0 | 44 | 44 |
| tracked-assume-new | 200 | 0 | 1 | 200 | 201 |
| unchecked-attribute | 227 | 0 | 0 | 227 | 227 |
| unsafe-block | 2903 | 192 | 299 | 3095 | 3202 |
| unsafe-extern | 161 | 11 | 6 | 172 | 167 |
| unsafe-fn | 1576 | 109 | 70 | 1685 | 1646 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5845 | 421 | 736 | 6266 | 6581 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2903 | 192 | 299 | 3095 | 3202 |
| unsafe-extern | 161 | 11 | 6 | 172 | 167 |
| unsafe-fn | 1576 | 109 | 70 | 1685 | 1646 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4650 | 312 | 375 | 4962 | 5025 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 421 | 33 | 0 | 0 | 26 | 53 | 0 | 0 | 26 | 1 | 2 | 6 | 395 | 2 | 965 |
| partly | 5 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 0 | 4 | 0 | 152 | 0 | 174 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 81 | 0 | 0 | 9 | 10 | 1 | 5 | 319 | 0 | 458 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 1 | 15 | 484 | 38 | 2 | 37 | 196 | 132 | 2 | 2382 | 69 | 3360 |
| **all** | 433 | 37 | 1 | 1 | 70 | 626 | 38 | 2 | 74 | 207 | 139 | 13 | 3250 | 71 | 4962 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 549 | 11 | 0 | 47 | 0 | 135 | 742 |
| other | 3 | 4 | 3 | 81 | 0 | 725 | 816 |
| boundary | 413 | 159 | 2 | 330 | 0 | 2424 | 3328 |
| unknown | 0 | 0 | 0 | 0 | 0 | 76 | 76 |

Provable with Verus and not proven: 193.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 367 | 33 | 0 | 0 | 26 | 53 | 0 | 0 | 26 | 1 | 2 | 6 | 397 | 2 | 913 |
| partly | 5 | 1 | 0 | 0 | 2 | 9 | 0 | 0 | 2 | 0 | 4 | 0 | 154 | 0 | 177 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 81 | 0 | 0 | 9 | 10 | 1 | 5 | 306 | 0 | 445 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 1 | 21 | 493 | 38 | 2 | 37 | 196 | 132 | 2 | 2493 | 69 | 3485 |
| **all** | 378 | 37 | 1 | 1 | 76 | 636 | 38 | 2 | 74 | 207 | 139 | 13 | 3352 | 71 | 5025 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 494 | 11 | 0 | 47 | 0 | 123 | 675 |
| other | 3 | 5 | 3 | 81 | 0 | 741 | 833 |
| boundary | 416 | 161 | 2 | 317 | 0 | 2545 | 3441 |
| unknown | 0 | 0 | 0 | 0 | 0 | 76 | 76 |

Provable with Verus and not proven: 181.

## Quality of the ledger

Classes of shipped unsafe code: 1741 by machine (71 of them unknown), 3546 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 975, unsafe-extern 176, unsafe-fn 386, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1578, function type 56, unsafe-block 3402, unsafe-extern 178, unsafe-fn 1755, unsafe-impl 10; 6979 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1294 | 0 | 0 | 0 | 0 | 0 | 1294 | 801 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 48 |
| pbt | 407 | 0 | 0 | 0 | 0 | 123 | 530 | 924 |
