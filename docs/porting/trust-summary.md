# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 275 | 68 | 280 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 489 | 17 | 8 | 506 | 497 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 89 | 0 | 0 | 89 | 89 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 43 | 0 | 0 | 43 | 43 |
| tracked-assume-new | 205 | 0 | 1 | 205 | 206 |
| unchecked-attribute | 104 | 0 | 0 | 104 | 104 |
| unsafe-block | 2909 | 197 | 312 | 3106 | 3221 |
| unsafe-extern | 176 | 11 | 8 | 187 | 184 |
| unsafe-fn | 1525 | 109 | 71 | 1634 | 1596 |
| unsafe-impl | 11 | 0 | 0 | 11 | 11 |
| **all** | 5703 | 421 | 746 | 6124 | 6449 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2909 | 197 | 312 | 3106 | 3221 |
| unsafe-extern | 176 | 11 | 8 | 187 | 184 |
| unsafe-fn | 1525 | 109 | 71 | 1634 | 1596 |
| unsafe-impl | 11 | 0 | 0 | 11 | 11 |
| **all** | 4621 | 317 | 391 | 4938 | 5012 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 411 | 32 | 0 | 0 | 29 | 50 | 0 | 0 | 28 | 2 | 2 | 5 | 331 | 0 | 890 |
| partly | 5 | 2 | 0 | 0 | 2 | 6 | 0 | 0 | 2 | 0 | 2 | 2 | 135 | 1 | 157 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 24 | 101 | 0 | 0 | 6 | 12 | 2 | 1 | 309 | 0 | 462 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 29 | 0 | 1 | 1 | 36 | 553 | 38 | 2 | 33 | 188 | 116 | 2 | 2424 | 0 | 3423 |
| **all** | 451 | 37 | 1 | 1 | 92 | 711 | 38 | 2 | 69 | 202 | 122 | 10 | 3201 | 1 | 4938 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 526 | 13 | 0 | 52 | 0 | 267 | 858 |
| other | 3 | 3 | 4 | 93 | 0 | 708 | 811 |
| boundary | 361 | 140 | 2 | 317 | 0 | 2407 | 3227 |
| unknown | 0 | 1 | 0 | 0 | 0 | 41 | 42 |

Provable with Verus and not proven: 332.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 359 | 32 | 0 | 0 | 29 | 50 | 0 | 0 | 28 | 2 | 2 | 5 | 331 | 2 | 840 |
| partly | 5 | 2 | 0 | 0 | 2 | 7 | 0 | 0 | 2 | 0 | 2 | 2 | 137 | 1 | 160 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 24 | 101 | 0 | 0 | 6 | 12 | 2 | 1 | 292 | 0 | 445 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 30 | 0 | 1 | 1 | 42 | 568 | 38 | 2 | 33 | 188 | 116 | 2 | 2540 | 0 | 3561 |
| **all** | 400 | 37 | 1 | 1 | 98 | 727 | 38 | 2 | 69 | 202 | 122 | 10 | 3302 | 3 | 5012 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 475 | 13 | 0 | 52 | 0 | 263 | 803 |
| other | 3 | 4 | 4 | 93 | 0 | 726 | 830 |
| boundary | 362 | 142 | 2 | 300 | 0 | 2528 | 3334 |
| unknown | 0 | 1 | 0 | 0 | 0 | 44 | 45 |

Provable with Verus and not proven: 328.

## Quality of the ledger

Classes of shipped unsafe code: 1851 by machine (3 of them unknown), 3428 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1093, unsafe-extern 193, unsafe-fn 411, unsafe-impl 4.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3427, unsafe-extern 195, unsafe-fn 1706, unsafe-impl 11; 6958 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1099 | 0 | 0 | 0 | 0 | 0 | 1099 | 660 |
| mutation | 41 | 0 | 9 | 6 | 1 | 0 | 57 | 22 |
| pbt | 398 | 0 | 0 | 0 | 0 | 121 | 519 | 902 |
