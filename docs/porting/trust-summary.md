# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 65 | 277 | 70 | 282 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 494 | 20 | 12 | 514 | 506 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 79 | 0 | 0 | 79 | 79 |
| global-asm | 136 | 23 | 71 | 159 | 207 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 44 | 0 | 0 | 44 | 44 |
| tracked-assume-new | 192 | 0 | 1 | 192 | 193 |
| unchecked-attribute | 239 | 0 | 0 | 239 | 239 |
| unsafe-block | 2922 | 192 | 303 | 3114 | 3225 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1576 | 109 | 70 | 1685 | 1646 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5863 | 421 | 740 | 6284 | 6603 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2922 | 192 | 303 | 3114 | 3225 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1576 | 109 | 70 | 1685 | 1646 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4670 | 312 | 379 | 4982 | 5049 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 432 | 33 | 0 | 0 | 26 | 55 | 0 | 0 | 27 | 1 | 2 | 6 | 415 | 2 | 999 |
| partly | 5 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 0 | 4 | 0 | 155 | 0 | 177 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 83 | 0 | 0 | 9 | 10 | 1 | 5 | 317 | 0 | 458 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 1 | 15 | 494 | 38 | 2 | 37 | 196 | 132 | 2 | 2354 | 69 | 3342 |
| **all** | 444 | 37 | 1 | 1 | 70 | 641 | 38 | 2 | 75 | 207 | 139 | 13 | 3243 | 71 | 4982 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 562 | 11 | 0 | 47 | 0 | 135 | 755 |
| other | 3 | 4 | 4 | 83 | 0 | 736 | 830 |
| boundary | 434 | 162 | 2 | 328 | 0 | 2395 | 3321 |
| unknown | 0 | 0 | 0 | 0 | 0 | 76 | 76 |

Provable with Verus and not proven: 193.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 382 | 33 | 0 | 0 | 26 | 55 | 0 | 0 | 27 | 1 | 2 | 6 | 417 | 2 | 951 |
| partly | 5 | 1 | 0 | 0 | 2 | 9 | 0 | 0 | 2 | 0 | 4 | 0 | 157 | 0 | 180 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 83 | 0 | 0 | 9 | 10 | 1 | 5 | 304 | 0 | 445 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 1 | 21 | 503 | 38 | 2 | 37 | 196 | 132 | 2 | 2465 | 69 | 3467 |
| **all** | 393 | 37 | 1 | 1 | 76 | 651 | 38 | 2 | 75 | 207 | 139 | 13 | 3345 | 71 | 5049 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 511 | 11 | 0 | 47 | 0 | 123 | 692 |
| other | 3 | 5 | 4 | 83 | 0 | 752 | 847 |
| boundary | 437 | 164 | 2 | 315 | 0 | 2516 | 3434 |
| unknown | 0 | 0 | 0 | 0 | 0 | 76 | 76 |

Provable with Verus and not proven: 181.

## Quality of the ledger

Classes of shipped unsafe code: 1730 by machine (71 of them unknown), 3580 by reading, 51 after an attempted proof.

No safety condition is written: unsafe-block 972, unsafe-extern 177, unsafe-fn 384, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1582, function type 56, unsafe-block 3425, unsafe-extern 179, unsafe-fn 1755, unsafe-impl 10; 7007 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1294 | 0 | 0 | 0 | 0 | 0 | 1294 | 804 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 48 |
| pbt | 406 | 0 | 0 | 0 | 0 | 123 | 529 | 923 |
