# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 275 | 68 | 280 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 491 | 20 | 12 | 511 | 503 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 87 | 0 | 0 | 87 | 87 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 44 | 0 | 0 | 44 | 44 |
| tracked-assume-new | 193 | 0 | 1 | 193 | 194 |
| unchecked-attribute | 109 | 0 | 0 | 109 | 109 |
| unsafe-block | 2870 | 196 | 309 | 3066 | 3179 |
| unsafe-extern | 172 | 11 | 8 | 183 | 180 |
| unsafe-fn | 1520 | 109 | 71 | 1629 | 1591 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5648 | 423 | 747 | 6071 | 6395 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2870 | 196 | 309 | 3066 | 3179 |
| unsafe-extern | 172 | 11 | 8 | 183 | 180 |
| unsafe-fn | 1520 | 109 | 71 | 1629 | 1591 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4572 | 316 | 388 | 4888 | 4960 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 411 | 32 | 0 | 0 | 29 | 50 | 0 | 0 | 28 | 2 | 2 | 5 | 354 | 913 |
| partly | 5 | 2 | 0 | 0 | 2 | 7 | 0 | 0 | 2 | 0 | 2 | 2 | 139 | 161 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 31 | 83 | 0 | 0 | 7 | 11 | 2 | 7 | 318 | 466 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 1 | 21 | 530 | 38 | 2 | 34 | 180 | 116 | 2 | 2416 | 3342 |
| **all** | 423 | 37 | 1 | 1 | 84 | 671 | 38 | 2 | 71 | 193 | 122 | 16 | 3229 | 4888 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 526 | 13 | 0 | 50 | 0 | 178 | 767 |
| other | 3 | 4 | 4 | 83 | 0 | 729 | 823 |
| boundary | 384 | 144 | 2 | 333 | 0 | 2435 | 3298 |
| unknown | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

Provable with Verus and not proven: 241.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 359 | 32 | 0 | 0 | 29 | 50 | 0 | 0 | 28 | 2 | 2 | 5 | 356 | 863 |
| partly | 5 | 2 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 0 | 2 | 2 | 141 | 164 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 31 | 83 | 0 | 0 | 7 | 11 | 2 | 7 | 305 | 453 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 1 | 27 | 545 | 38 | 2 | 34 | 180 | 116 | 2 | 2528 | 3474 |
| **all** | 370 | 37 | 1 | 1 | 90 | 687 | 38 | 2 | 71 | 193 | 122 | 16 | 3332 | 4960 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 473 | 13 | 0 | 50 | 0 | 172 | 708 |
| other | 3 | 5 | 4 | 83 | 0 | 747 | 842 |
| boundary | 387 | 146 | 2 | 320 | 0 | 2555 | 3410 |
| unknown | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

Provable with Verus and not proven: 235.

## Quality of the ledger

Classes of shipped unsafe code: 1742 by machine (0 of them unknown), 3484 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1031, unsafe-extern 189, unsafe-fn 394, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3384, unsafe-extern 191, unsafe-fn 1701, unsafe-impl 10; 6905 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1087 | 0 | 0 | 0 | 0 | 0 | 1087 | 647 |
| mutation | 41 | 0 | 9 | 6 | 1 | 0 | 57 | 22 |
| pbt | 409 | 0 | 0 | 0 | 0 | 116 | 525 | 932 |
