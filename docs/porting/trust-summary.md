# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 275 | 68 | 280 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 509 | 17 | 8 | 526 | 517 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 89 | 0 | 0 | 89 | 89 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 43 | 0 | 0 | 43 | 43 |
| tracked-assume-new | 196 | 0 | 1 | 196 | 197 |
| unchecked-attribute | 107 | 0 | 0 | 107 | 107 |
| unsafe-block | 2900 | 197 | 312 | 3097 | 3212 |
| unsafe-extern | 175 | 11 | 8 | 186 | 183 |
| unsafe-fn | 1521 | 109 | 71 | 1630 | 1592 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5702 | 421 | 746 | 6123 | 6448 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2900 | 197 | 312 | 3097 | 3212 |
| unsafe-extern | 175 | 11 | 8 | 186 | 183 |
| unsafe-fn | 1521 | 109 | 71 | 1630 | 1592 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4606 | 317 | 391 | 4923 | 4997 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 411 | 32 | 0 | 0 | 29 | 50 | 0 | 0 | 28 | 2 | 2 | 5 | 340 | 0 | 899 |
| partly | 5 | 2 | 0 | 0 | 2 | 6 | 0 | 0 | 2 | 0 | 2 | 2 | 139 | 0 | 160 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 30 | 101 | 0 | 0 | 6 | 12 | 2 | 7 | 314 | 0 | 479 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 11 | 0 | 1 | 1 | 36 | 543 | 38 | 2 | 32 | 183 | 116 | 2 | 2414 | 0 | 3379 |
| **all** | 433 | 37 | 1 | 1 | 98 | 701 | 38 | 2 | 68 | 197 | 122 | 16 | 3209 | 0 | 4923 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 526 | 13 | 0 | 58 | 0 | 244 | 841 |
| other | 3 | 3 | 4 | 93 | 0 | 702 | 805 |
| boundary | 370 | 144 | 2 | 328 | 0 | 2402 | 3246 |
| unknown | 0 | 0 | 0 | 0 | 0 | 31 | 31 |

Provable with Verus and not proven: 315.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 359 | 32 | 0 | 0 | 29 | 50 | 0 | 0 | 28 | 2 | 2 | 5 | 340 | 2 | 849 |
| partly | 5 | 2 | 0 | 0 | 2 | 7 | 0 | 0 | 2 | 0 | 2 | 2 | 141 | 0 | 163 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 30 | 101 | 0 | 0 | 6 | 12 | 2 | 7 | 297 | 0 | 462 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 12 | 0 | 1 | 1 | 42 | 558 | 38 | 2 | 32 | 183 | 116 | 2 | 2530 | 0 | 3517 |
| **all** | 382 | 37 | 1 | 1 | 104 | 717 | 38 | 2 | 68 | 197 | 122 | 16 | 3310 | 2 | 4997 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 475 | 13 | 0 | 58 | 0 | 240 | 786 |
| other | 3 | 4 | 4 | 93 | 0 | 720 | 824 |
| boundary | 371 | 146 | 2 | 311 | 0 | 2523 | 3353 |
| unknown | 0 | 0 | 0 | 0 | 0 | 34 | 34 |

Provable with Verus and not proven: 311.

## Quality of the ledger

Classes of shipped unsafe code: 1811 by machine (2 of them unknown), 3453 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1064, unsafe-extern 192, unsafe-fn 402, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3418, unsafe-extern 194, unsafe-fn 1702, unsafe-impl 10; 6943 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1099 | 0 | 0 | 0 | 0 | 0 | 1099 | 660 |
| mutation | 41 | 0 | 9 | 6 | 1 | 0 | 57 | 22 |
| pbt | 416 | 0 | 0 | 0 | 0 | 123 | 539 | 933 |
