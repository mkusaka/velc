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
| ghost-assume-new | 89 | 0 | 0 | 89 | 89 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 42 | 0 | 0 | 42 | 42 |
| tracked-assume-new | 201 | 0 | 1 | 201 | 202 |
| unchecked-attribute | 86 | 0 | 0 | 86 | 86 |
| unsafe-block | 2953 | 197 | 311 | 3150 | 3264 |
| unsafe-extern | 182 | 11 | 8 | 193 | 190 |
| unsafe-fn | 1521 | 109 | 71 | 1630 | 1592 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 5683 | 421 | 747 | 6104 | 6430 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2953 | 197 | 311 | 3150 | 3264 |
| unsafe-extern | 182 | 11 | 8 | 193 | 190 |
| unsafe-fn | 1521 | 109 | 71 | 1630 | 1592 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 4663 | 317 | 390 | 4980 | 5053 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 409 | 32 | 0 | 0 | 18 | 17 | 0 | 6 | 0 | 0 | 0 | 235 | 56 | 773 |
| partly | 5 | 2 | 0 | 0 | 9 | 4 | 0 | 17 | 0 | 0 | 0 | 172 | 8 | 217 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 0 | 24 | 102 | 0 | 4 | 3 | 2 | 0 | 285 | 10 | 436 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 25 | 435 | 37 | 12 | 90 | 80 | 2 | 2101 | 755 | 3548 |
| **all** | 428 | 37 | 1 | 1 | 77 | 559 | 37 | 39 | 93 | 82 | 2 | 2795 | 829 | 4980 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 530 | 13 | 0 | 51 | 0 | 259 | 853 |
| other | 3 | 2 | 4 | 88 | 0 | 446 | 543 |
| boundary | 240 | 194 | 2 | 287 | 0 | 2052 | 2775 |
| unknown | 0 | 8 | 0 | 10 | 0 | 791 | 809 |

Provable with Verus and not proven: 341.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 357 | 32 | 0 | 0 | 18 | 17 | 0 | 6 | 0 | 0 | 0 | 235 | 55 | 720 |
| partly | 5 | 2 | 0 | 0 | 9 | 5 | 0 | 17 | 0 | 0 | 0 | 174 | 8 | 220 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 0 | 24 | 102 | 0 | 4 | 3 | 2 | 0 | 272 | 8 | 421 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 26 | 461 | 37 | 12 | 90 | 80 | 2 | 2231 | 735 | 3686 |
| **all** | 377 | 37 | 1 | 1 | 78 | 586 | 37 | 39 | 93 | 82 | 2 | 2914 | 806 | 5053 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 477 | 13 | 0 | 51 | 0 | 260 | 801 |
| other | 3 | 3 | 4 | 88 | 0 | 470 | 568 |
| boundary | 240 | 196 | 2 | 274 | 0 | 2185 | 2897 |
| unknown | 0 | 8 | 0 | 8 | 0 | 771 | 787 |

Provable with Verus and not proven: 337.

## Quality of the ledger

Classes of shipped unsafe code: 2643 by machine (846 of them unknown), 2677 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1127, unsafe-extern 197, unsafe-fn 423, unsafe-impl 4.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3469, unsafe-extern 201, unsafe-fn 1701, unsafe-impl 7; 6997 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1102 | 0 | 0 | 0 | 0 | 0 | 1102 | 662 |
| mutation | 41 | 0 | 9 | 6 | 1 | 0 | 57 | 22 |
| pbt | 382 | 0 | 0 | 0 | 0 | 117 | 499 | 870 |
