# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 65 | 280 | 70 | 285 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 502 | 17 | 12 | 519 | 514 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 55 | 0 | 0 | 55 | 55 |
| global-asm | 136 | 23 | 71 | 159 | 207 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 44 | 0 | 0 | 44 | 44 |
| tracked-assume-new | 163 | 0 | 1 | 163 | 164 |
| unchecked-attribute | 281 | 0 | 0 | 281 | 281 |
| unsafe-block | 2964 | 178 | 311 | 3142 | 3275 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1603 | 96 | 68 | 1699 | 1671 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5929 | 391 | 749 | 6320 | 6678 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2964 | 178 | 311 | 3142 | 3275 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1603 | 96 | 68 | 1699 | 1671 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4739 | 285 | 385 | 5024 | 5124 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 440 | 33 | 0 | 0 | 26 | 55 | 0 | 0 | 27 | 2 | 2 | 6 | 480 | 19 | 1090 |
| partly | 5 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 9 | 4 | 0 | 158 | 8 | 197 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 0 | 27 | 83 | 0 | 0 | 9 | 12 | 1 | 5 | 319 | 0 | 463 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 1 | 16 | 493 | 38 | 2 | 37 | 196 | 132 | 2 | 2279 | 71 | 3269 |
| **all** | 452 | 37 | 1 | 1 | 72 | 639 | 38 | 2 | 75 | 219 | 139 | 13 | 3238 | 98 | 5024 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 587 | 11 | 0 | 48 | 0 | 134 | 780 |
| other | 4 | 13 | 3 | 85 | 0 | 735 | 840 |
| boundary | 499 | 165 | 2 | 330 | 0 | 2322 | 3318 |
| unknown | 0 | 8 | 0 | 0 | 0 | 78 | 86 |

Provable with Verus and not proven: 193.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 414 | 33 | 0 | 0 | 26 | 55 | 0 | 0 | 27 | 2 | 2 | 6 | 482 | 18 | 1065 |
| partly | 5 | 1 | 0 | 0 | 2 | 9 | 0 | 0 | 2 | 9 | 4 | 0 | 160 | 8 | 200 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 0 | 27 | 83 | 0 | 0 | 9 | 12 | 1 | 5 | 312 | 0 | 456 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 1 | 22 | 502 | 38 | 2 | 37 | 196 | 132 | 2 | 2394 | 71 | 3398 |
| **all** | 425 | 37 | 1 | 1 | 78 | 649 | 38 | 2 | 75 | 219 | 139 | 13 | 3350 | 97 | 5124 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 559 | 11 | 0 | 48 | 0 | 122 | 740 |
| other | 4 | 14 | 3 | 85 | 0 | 751 | 857 |
| boundary | 502 | 167 | 2 | 323 | 0 | 2447 | 3441 |
| unknown | 0 | 8 | 0 | 0 | 0 | 78 | 86 |

Provable with Verus and not proven: 181.

## Quality of the ledger

Classes of shipped unsafe code: 1728 by machine (98 of them unknown), 3631 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 971, unsafe-extern 177, unsafe-fn 380, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1581, function type 56, unsafe-block 3461, unsafe-extern 179, unsafe-fn 1767, unsafe-impl 10; 7054 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1298 | 0 | 0 | 0 | 0 | 0 | 1298 | 814 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 48 |
| pbt | 409 | 0 | 0 | 0 | 0 | 125 | 534 | 931 |
