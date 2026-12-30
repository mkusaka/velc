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
| ghost-assume-new | 54 | 0 | 0 | 54 | 54 |
| global-asm | 137 | 23 | 71 | 160 | 208 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 44 | 0 | 0 | 44 | 44 |
| tracked-assume-new | 161 | 0 | 1 | 161 | 162 |
| unchecked-attribute | 285 | 0 | 0 | 285 | 285 |
| unsafe-block | 2964 | 178 | 311 | 3142 | 3275 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1604 | 96 | 68 | 1700 | 1672 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5932 | 391 | 749 | 6323 | 6681 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2964 | 178 | 311 | 3142 | 3275 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1604 | 96 | 68 | 1700 | 1672 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4740 | 285 | 385 | 5025 | 5125 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 439 | 33 | 0 | 0 | 26 | 55 | 0 | 0 | 27 | 2 | 2 | 6 | 486 | 19 | 1095 |
| partly | 5 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 9 | 4 | 0 | 158 | 8 | 197 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 0 | 27 | 83 | 0 | 0 | 9 | 12 | 1 | 5 | 319 | 0 | 463 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 1 | 16 | 493 | 38 | 2 | 37 | 196 | 132 | 2 | 2275 | 71 | 3265 |
| **all** | 451 | 37 | 1 | 1 | 72 | 639 | 38 | 2 | 75 | 219 | 139 | 13 | 3240 | 98 | 5025 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 586 | 11 | 0 | 48 | 0 | 134 | 779 |
| other | 4 | 13 | 3 | 85 | 0 | 735 | 840 |
| boundary | 505 | 165 | 2 | 330 | 0 | 2318 | 3320 |
| unknown | 0 | 8 | 0 | 0 | 0 | 78 | 86 |

Provable with Verus and not proven: 193.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 413 | 33 | 0 | 0 | 26 | 55 | 0 | 0 | 27 | 2 | 2 | 6 | 488 | 18 | 1070 |
| partly | 5 | 1 | 0 | 0 | 2 | 9 | 0 | 0 | 2 | 9 | 4 | 0 | 160 | 8 | 200 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 0 | 27 | 83 | 0 | 0 | 9 | 12 | 1 | 5 | 312 | 0 | 456 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 1 | 22 | 502 | 38 | 2 | 37 | 196 | 132 | 2 | 2390 | 71 | 3394 |
| **all** | 424 | 37 | 1 | 1 | 78 | 649 | 38 | 2 | 75 | 219 | 139 | 13 | 3352 | 97 | 5125 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 558 | 11 | 0 | 48 | 0 | 122 | 739 |
| other | 4 | 14 | 3 | 85 | 0 | 751 | 857 |
| boundary | 508 | 167 | 2 | 323 | 0 | 2443 | 3443 |
| unknown | 0 | 8 | 0 | 0 | 0 | 78 | 86 |

Provable with Verus and not proven: 181.

## Quality of the ledger

Classes of shipped unsafe code: 1725 by machine (98 of them unknown), 3635 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 971, unsafe-extern 177, unsafe-fn 380, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1582, function type 56, unsafe-block 3461, unsafe-extern 179, unsafe-fn 1768, unsafe-impl 10; 7056 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1298 | 0 | 0 | 0 | 0 | 0 | 1298 | 814 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 48 |
| pbt | 409 | 0 | 0 | 0 | 0 | 125 | 534 | 931 |
