# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 65 | 280 | 70 | 285 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 498 | 17 | 12 | 515 | 510 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 77 | 0 | 0 | 77 | 77 |
| global-asm | 136 | 23 | 71 | 159 | 207 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 44 | 0 | 0 | 44 | 44 |
| tracked-assume-new | 188 | 0 | 1 | 188 | 189 |
| unchecked-attribute | 242 | 0 | 0 | 242 | 242 |
| unsafe-block | 2939 | 178 | 308 | 3117 | 3247 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1591 | 97 | 69 | 1688 | 1660 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5896 | 392 | 747 | 6288 | 6643 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2939 | 178 | 308 | 3117 | 3247 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1591 | 97 | 69 | 1688 | 1660 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4702 | 286 | 383 | 4988 | 5085 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 434 | 33 | 0 | 0 | 26 | 55 | 0 | 0 | 27 | 1 | 2 | 6 | 420 | 2 | 1006 |
| partly | 5 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 3 | 4 | 0 | 156 | 0 | 181 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 83 | 0 | 0 | 9 | 12 | 1 | 5 | 317 | 0 | 460 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 1 | 15 | 494 | 38 | 2 | 37 | 196 | 132 | 2 | 2348 | 69 | 3336 |
| **all** | 446 | 37 | 1 | 1 | 70 | 640 | 38 | 2 | 75 | 212 | 139 | 13 | 3243 | 71 | 4988 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 564 | 11 | 0 | 47 | 0 | 135 | 757 |
| other | 3 | 7 | 3 | 85 | 0 | 736 | 834 |
| boundary | 439 | 163 | 2 | 328 | 0 | 2389 | 3321 |
| unknown | 0 | 0 | 0 | 0 | 0 | 76 | 76 |

Provable with Verus and not proven: 193.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 404 | 33 | 0 | 0 | 26 | 55 | 0 | 0 | 27 | 1 | 2 | 6 | 422 | 2 | 978 |
| partly | 5 | 1 | 0 | 0 | 2 | 9 | 0 | 0 | 2 | 3 | 4 | 0 | 158 | 0 | 184 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 83 | 0 | 0 | 9 | 12 | 1 | 5 | 310 | 0 | 453 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 1 | 21 | 503 | 38 | 2 | 37 | 196 | 132 | 2 | 2463 | 69 | 3465 |
| **all** | 415 | 37 | 1 | 1 | 76 | 650 | 38 | 2 | 75 | 212 | 139 | 13 | 3355 | 71 | 5085 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 533 | 11 | 0 | 47 | 0 | 123 | 714 |
| other | 3 | 8 | 3 | 85 | 0 | 752 | 851 |
| boundary | 442 | 165 | 2 | 321 | 0 | 2514 | 3444 |
| unknown | 0 | 0 | 0 | 0 | 0 | 76 | 76 |

Provable with Verus and not proven: 181.

## Quality of the ledger

Classes of shipped unsafe code: 1728 by machine (71 of them unknown), 3593 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 971, unsafe-extern 177, unsafe-fn 385, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1582, function type 56, unsafe-block 3433, unsafe-extern 179, unsafe-fn 1757, unsafe-impl 10; 7017 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1293 | 0 | 0 | 0 | 0 | 0 | 1293 | 804 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 48 |
| pbt | 406 | 0 | 0 | 0 | 0 | 123 | 529 | 925 |
