# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 276 | 68 | 281 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 468 | 17 | 9 | 485 | 477 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 88 | 0 | 0 | 88 | 88 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 42 | 0 | 0 | 42 | 42 |
| tracked-assume-new | 202 | 0 | 1 | 202 | 203 |
| unchecked-attribute | 86 | 0 | 0 | 86 | 86 |
| unsafe-block | 2954 | 197 | 311 | 3151 | 3265 |
| unsafe-extern | 182 | 11 | 8 | 193 | 190 |
| unsafe-fn | 1521 | 109 | 71 | 1630 | 1592 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 5686 | 421 | 747 | 6107 | 6433 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2954 | 197 | 311 | 3151 | 3265 |
| unsafe-extern | 182 | 11 | 8 | 193 | 190 |
| unsafe-fn | 1521 | 109 | 71 | 1630 | 1592 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 4664 | 317 | 390 | 4981 | 5054 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 409 | 32 | 0 | 0 | 21 | 15 | 0 | 6 | 0 | 0 | 0 | 256 | 56 | 795 |
| partly | 5 | 2 | 0 | 0 | 3 | 7 | 0 | 17 | 0 | 0 | 0 | 153 | 8 | 195 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 0 | 24 | 102 | 0 | 4 | 3 | 0 | 0 | 287 | 10 | 436 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 25 | 435 | 37 | 12 | 90 | 80 | 2 | 2102 | 755 | 3549 |
| **all** | 428 | 37 | 1 | 1 | 74 | 560 | 37 | 39 | 93 | 80 | 2 | 2800 | 829 | 4981 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 529 | 11 | 0 | 51 | 0 | 259 | 850 |
| other | 1 | 5 | 4 | 88 | 0 | 446 | 544 |
| boundary | 265 | 171 | 2 | 287 | 0 | 2053 | 2778 |
| unknown | 0 | 8 | 0 | 10 | 0 | 791 | 809 |

Provable with Verus and not proven: 321.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 357 | 32 | 0 | 0 | 21 | 15 | 0 | 6 | 0 | 0 | 0 | 256 | 55 | 742 |
| partly | 5 | 2 | 0 | 0 | 3 | 8 | 0 | 17 | 0 | 0 | 0 | 155 | 8 | 198 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 0 | 24 | 102 | 0 | 4 | 3 | 0 | 0 | 274 | 8 | 421 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 26 | 461 | 37 | 12 | 90 | 80 | 2 | 2232 | 735 | 3687 |
| **all** | 377 | 37 | 1 | 1 | 75 | 587 | 37 | 39 | 93 | 80 | 2 | 2919 | 806 | 5054 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 476 | 11 | 0 | 51 | 0 | 260 | 798 |
| other | 1 | 6 | 4 | 88 | 0 | 470 | 569 |
| boundary | 265 | 173 | 2 | 274 | 0 | 2186 | 2900 |
| unknown | 0 | 8 | 0 | 8 | 0 | 771 | 787 |

Provable with Verus and not proven: 322.

## Quality of the ledger

Classes of shipped unsafe code: 2644 by machine (846 of them unknown), 2677 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1127, unsafe-extern 197, unsafe-fn 423, unsafe-impl 4.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3470, unsafe-extern 201, unsafe-fn 1701, unsafe-impl 7; 6998 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1102 | 0 | 0 | 0 | 0 | 0 | 1102 | 659 |
| mutation | 41 | 0 | 9 | 6 | 1 | 0 | 57 | 22 |
| pbt | 373 | 0 | 0 | 0 | 0 | 113 | 486 | 853 |
