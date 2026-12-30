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
| ghost-assume-new | 67 | 0 | 0 | 67 | 67 |
| global-asm | 136 | 23 | 71 | 159 | 207 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 44 | 0 | 0 | 44 | 44 |
| tracked-assume-new | 177 | 0 | 1 | 177 | 178 |
| unchecked-attribute | 259 | 0 | 0 | 259 | 259 |
| unsafe-block | 2952 | 178 | 310 | 3130 | 3262 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1596 | 96 | 68 | 1692 | 1664 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5911 | 391 | 748 | 6302 | 6659 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2952 | 178 | 310 | 3130 | 3262 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1596 | 96 | 68 | 1692 | 1664 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4720 | 285 | 384 | 5005 | 5104 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 440 | 33 | 0 | 0 | 26 | 55 | 0 | 0 | 27 | 1 | 2 | 6 | 454 | 5 | 1049 |
| partly | 5 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 8 | 4 | 0 | 159 | 0 | 189 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 0 | 27 | 83 | 0 | 0 | 9 | 12 | 1 | 5 | 317 | 0 | 461 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 1 | 17 | 494 | 38 | 2 | 37 | 196 | 132 | 2 | 2310 | 70 | 3301 |
| **all** | 452 | 37 | 1 | 1 | 73 | 640 | 38 | 2 | 75 | 217 | 139 | 13 | 3242 | 75 | 5005 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 573 | 11 | 0 | 48 | 0 | 135 | 767 |
| other | 3 | 12 | 3 | 85 | 0 | 736 | 839 |
| boundary | 473 | 166 | 2 | 328 | 0 | 2353 | 3322 |
| unknown | 0 | 0 | 0 | 0 | 0 | 77 | 77 |

Provable with Verus and not proven: 194.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 413 | 33 | 0 | 0 | 26 | 55 | 0 | 0 | 27 | 1 | 2 | 6 | 456 | 4 | 1023 |
| partly | 5 | 1 | 0 | 0 | 2 | 9 | 0 | 0 | 2 | 8 | 4 | 0 | 161 | 0 | 192 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 0 | 27 | 83 | 0 | 0 | 9 | 12 | 1 | 5 | 310 | 0 | 454 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 1 | 23 | 503 | 38 | 2 | 37 | 196 | 132 | 2 | 2425 | 70 | 3430 |
| **all** | 424 | 37 | 1 | 1 | 79 | 650 | 38 | 2 | 75 | 217 | 139 | 13 | 3354 | 74 | 5104 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 544 | 11 | 0 | 48 | 0 | 123 | 726 |
| other | 3 | 13 | 3 | 85 | 0 | 752 | 856 |
| boundary | 476 | 168 | 2 | 321 | 0 | 2478 | 3445 |
| unknown | 0 | 0 | 0 | 0 | 0 | 77 | 77 |

Provable with Verus and not proven: 182.

## Quality of the ledger

Classes of shipped unsafe code: 1714 by machine (75 of them unknown), 3625 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 968, unsafe-extern 177, unsafe-fn 383, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1582, function type 56, unsafe-block 3448, unsafe-extern 179, unsafe-fn 1760, unsafe-impl 10; 7035 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1299 | 0 | 0 | 0 | 0 | 0 | 1299 | 813 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 48 |
| pbt | 408 | 0 | 0 | 0 | 0 | 123 | 531 | 930 |
