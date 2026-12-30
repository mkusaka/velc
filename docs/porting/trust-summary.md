# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 65 | 280 | 70 | 285 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 497 | 17 | 12 | 514 | 509 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 77 | 0 | 0 | 77 | 77 |
| global-asm | 136 | 23 | 71 | 159 | 207 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 44 | 0 | 0 | 44 | 44 |
| tracked-assume-new | 188 | 0 | 1 | 188 | 189 |
| unchecked-attribute | 244 | 0 | 0 | 244 | 244 |
| unsafe-block | 2937 | 178 | 308 | 3115 | 3245 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1590 | 97 | 69 | 1687 | 1659 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5894 | 392 | 747 | 6286 | 6641 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2937 | 178 | 308 | 3115 | 3245 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1590 | 97 | 69 | 1687 | 1659 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4699 | 286 | 383 | 4985 | 5082 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 434 | 33 | 0 | 0 | 26 | 55 | 0 | 0 | 27 | 1 | 2 | 6 | 429 | 2 | 1015 |
| partly | 5 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 0 | 4 | 0 | 157 | 0 | 179 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 83 | 0 | 0 | 9 | 10 | 1 | 5 | 317 | 0 | 458 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 1 | 15 | 494 | 38 | 2 | 37 | 196 | 132 | 2 | 2340 | 69 | 3328 |
| **all** | 446 | 37 | 1 | 1 | 70 | 640 | 38 | 2 | 75 | 207 | 139 | 13 | 3245 | 71 | 4985 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 564 | 11 | 0 | 47 | 0 | 135 | 757 |
| other | 3 | 4 | 3 | 83 | 0 | 736 | 829 |
| boundary | 448 | 164 | 2 | 328 | 0 | 2381 | 3323 |
| unknown | 0 | 0 | 0 | 0 | 0 | 76 | 76 |

Provable with Verus and not proven: 193.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 404 | 33 | 0 | 0 | 26 | 55 | 0 | 0 | 27 | 1 | 2 | 6 | 431 | 2 | 987 |
| partly | 5 | 1 | 0 | 0 | 2 | 9 | 0 | 0 | 2 | 0 | 4 | 0 | 159 | 0 | 182 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 83 | 0 | 0 | 9 | 10 | 1 | 5 | 310 | 0 | 451 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 1 | 21 | 503 | 38 | 2 | 37 | 196 | 132 | 2 | 2455 | 69 | 3457 |
| **all** | 415 | 37 | 1 | 1 | 76 | 650 | 38 | 2 | 75 | 207 | 139 | 13 | 3357 | 71 | 5082 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 533 | 11 | 0 | 47 | 0 | 123 | 714 |
| other | 3 | 5 | 3 | 83 | 0 | 752 | 846 |
| boundary | 451 | 166 | 2 | 321 | 0 | 2506 | 3446 |
| unknown | 0 | 0 | 0 | 0 | 0 | 76 | 76 |

Provable with Verus and not proven: 181.

## Quality of the ledger

Classes of shipped unsafe code: 1728 by machine (71 of them unknown), 3590 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 969, unsafe-extern 177, unsafe-fn 383, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1582, function type 56, unsafe-block 3431, unsafe-extern 179, unsafe-fn 1756, unsafe-impl 10; 7014 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1293 | 0 | 0 | 0 | 0 | 0 | 1293 | 804 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 48 |
| pbt | 406 | 0 | 0 | 0 | 0 | 123 | 529 | 925 |
