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
| ghost-assume-new | 86 | 0 | 0 | 86 | 86 |
| global-asm | 134 | 23 | 71 | 157 | 205 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 44 | 0 | 0 | 44 | 44 |
| tracked-assume-new | 200 | 0 | 1 | 200 | 201 |
| unchecked-attribute | 226 | 0 | 0 | 226 | 226 |
| unsafe-block | 2910 | 192 | 299 | 3102 | 3209 |
| unsafe-extern | 161 | 11 | 6 | 172 | 167 |
| unsafe-fn | 1576 | 109 | 70 | 1685 | 1646 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5850 | 421 | 736 | 6271 | 6586 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2910 | 192 | 299 | 3102 | 3209 |
| unsafe-extern | 161 | 11 | 6 | 172 | 167 |
| unsafe-fn | 1576 | 109 | 70 | 1685 | 1646 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4657 | 312 | 375 | 4969 | 5032 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 417 | 33 | 0 | 0 | 26 | 53 | 0 | 0 | 26 | 1 | 2 | 6 | 394 | 2 | 960 |
| partly | 9 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 0 | 4 | 0 | 151 | 0 | 177 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 83 | 0 | 0 | 9 | 10 | 1 | 5 | 317 | 0 | 458 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 1 | 15 | 493 | 38 | 2 | 37 | 196 | 132 | 2 | 2381 | 69 | 3368 |
| **all** | 433 | 37 | 1 | 1 | 70 | 638 | 38 | 2 | 74 | 207 | 139 | 13 | 3245 | 71 | 4969 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 545 | 15 | 0 | 47 | 0 | 135 | 742 |
| other | 3 | 4 | 4 | 83 | 0 | 734 | 828 |
| boundary | 412 | 158 | 2 | 328 | 0 | 2423 | 3323 |
| unknown | 0 | 0 | 0 | 0 | 0 | 76 | 76 |

Provable with Verus and not proven: 197.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 364 | 33 | 0 | 0 | 26 | 53 | 0 | 0 | 26 | 1 | 2 | 6 | 396 | 2 | 909 |
| partly | 8 | 1 | 0 | 0 | 2 | 9 | 0 | 0 | 2 | 0 | 4 | 0 | 153 | 0 | 179 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 83 | 0 | 0 | 9 | 10 | 1 | 5 | 304 | 0 | 445 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 1 | 21 | 502 | 38 | 2 | 37 | 196 | 132 | 2 | 2492 | 69 | 3493 |
| **all** | 378 | 37 | 1 | 1 | 76 | 648 | 38 | 2 | 74 | 207 | 139 | 13 | 3347 | 71 | 5032 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 491 | 14 | 0 | 47 | 0 | 123 | 675 |
| other | 3 | 5 | 4 | 83 | 0 | 750 | 845 |
| boundary | 415 | 160 | 2 | 315 | 0 | 2544 | 3436 |
| unknown | 0 | 0 | 0 | 0 | 0 | 76 | 76 |

Provable with Verus and not proven: 184.

## Quality of the ledger

Classes of shipped unsafe code: 1741 by machine (71 of them unknown), 3552 by reading, 51 after an attempted proof.

No safety condition is written: unsafe-block 973, unsafe-extern 176, unsafe-fn 385, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1578, function type 56, unsafe-block 3409, unsafe-extern 178, unsafe-fn 1755, unsafe-impl 10; 6986 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1299 | 0 | 0 | 0 | 0 | 0 | 1299 | 802 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 48 |
| pbt | 406 | 0 | 0 | 0 | 0 | 123 | 529 | 923 |
