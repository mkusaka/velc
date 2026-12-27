# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 275 | 68 | 280 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 476 | 17 | 8 | 493 | 484 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 89 | 0 | 0 | 89 | 89 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 42 | 0 | 0 | 42 | 42 |
| tracked-assume-new | 200 | 0 | 1 | 200 | 201 |
| unchecked-attribute | 103 | 0 | 0 | 103 | 103 |
| unsafe-block | 2892 | 197 | 312 | 3089 | 3204 |
| unsafe-extern | 178 | 11 | 8 | 189 | 186 |
| unsafe-fn | 1518 | 109 | 71 | 1627 | 1589 |
| unsafe-impl | 11 | 0 | 0 | 11 | 11 |
| **all** | 5661 | 421 | 746 | 6082 | 6407 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2892 | 197 | 312 | 3089 | 3204 |
| unsafe-extern | 178 | 11 | 8 | 189 | 186 |
| unsafe-fn | 1518 | 109 | 71 | 1627 | 1589 |
| unsafe-impl | 11 | 0 | 0 | 11 | 11 |
| **all** | 4599 | 317 | 391 | 4916 | 4990 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 411 | 32 | 0 | 0 | 24 | 50 | 0 | 0 | 28 | 0 | 2 | 0 | 334 | 1 | 882 |
| partly | 5 | 2 | 0 | 0 | 2 | 6 | 0 | 0 | 2 | 0 | 2 | 0 | 132 | 0 | 151 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 24 | 101 | 0 | 0 | 4 | 12 | 0 | 0 | 301 | 0 | 449 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 29 | 0 | 1 | 1 | 36 | 559 | 38 | 2 | 32 | 182 | 120 | 2 | 2426 | 0 | 3428 |
| **all** | 451 | 37 | 1 | 1 | 87 | 717 | 38 | 2 | 66 | 194 | 124 | 2 | 3195 | 1 | 4916 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 522 | 11 | 0 | 51 | 0 | 272 | 856 |
| other | 3 | 3 | 4 | 93 | 0 | 710 | 813 |
| boundary | 357 | 137 | 2 | 305 | 0 | 2364 | 3165 |
| unknown | 0 | 0 | 0 | 0 | 0 | 82 | 82 |

Provable with Verus and not proven: 334.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 359 | 32 | 0 | 0 | 24 | 50 | 0 | 0 | 28 | 0 | 2 | 0 | 334 | 3 | 832 |
| partly | 5 | 2 | 0 | 0 | 2 | 7 | 0 | 0 | 2 | 0 | 2 | 0 | 134 | 0 | 154 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 24 | 101 | 0 | 0 | 4 | 12 | 0 | 0 | 284 | 0 | 432 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 30 | 0 | 1 | 1 | 42 | 574 | 38 | 2 | 32 | 182 | 120 | 2 | 2542 | 0 | 3566 |
| **all** | 400 | 37 | 1 | 1 | 93 | 733 | 38 | 2 | 66 | 194 | 124 | 2 | 3296 | 3 | 4990 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 471 | 11 | 0 | 51 | 0 | 268 | 801 |
| other | 3 | 4 | 4 | 93 | 0 | 728 | 832 |
| boundary | 358 | 139 | 2 | 288 | 0 | 2485 | 3272 |
| unknown | 0 | 0 | 0 | 0 | 0 | 85 | 85 |

Provable with Verus and not proven: 330.

## Quality of the ledger

Classes of shipped unsafe code: 1910 by machine (3 of them unknown), 3347 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1094, unsafe-extern 195, unsafe-fn 412, unsafe-impl 4.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3410, unsafe-extern 197, unsafe-fn 1699, unsafe-impl 11; 6936 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1099 | 0 | 0 | 0 | 0 | 0 | 1099 | 660 |
| mutation | 41 | 0 | 9 | 6 | 1 | 0 | 57 | 22 |
| pbt | 389 | 0 | 0 | 0 | 0 | 117 | 506 | 880 |
