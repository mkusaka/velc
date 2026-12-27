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
| tracked-assume-new | 201 | 0 | 1 | 201 | 202 |
| unchecked-attribute | 94 | 0 | 0 | 94 | 94 |
| unsafe-block | 2917 | 197 | 311 | 3114 | 3228 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1523 | 109 | 71 | 1632 | 1594 |
| unsafe-impl | 11 | 0 | 0 | 11 | 11 |
| **all** | 5676 | 421 | 747 | 6097 | 6423 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2917 | 197 | 311 | 3114 | 3228 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1523 | 109 | 71 | 1632 | 1594 |
| unsafe-impl | 11 | 0 | 0 | 11 | 11 |
| **all** | 4631 | 317 | 390 | 4948 | 5021 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 411 | 32 | 0 | 20 | 44 | 0 | 0 | 28 | 0 | 0 | 0 | 255 | 6 | 796 |
| partly | 5 | 2 | 0 | 9 | 7 | 0 | 0 | 2 | 0 | 0 | 0 | 175 | 0 | 200 |
| model only | 0 | 2 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 24 | 101 | 0 | 0 | 4 | 8 | 2 | 0 | 296 | 1 | 442 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 31 | 0 | 1 | 35 | 540 | 37 | 2 | 35 | 180 | 120 | 2 | 2466 | 55 | 3504 |
| **all** | 452 | 37 | 1 | 89 | 693 | 37 | 2 | 69 | 188 | 122 | 2 | 3194 | 62 | 4948 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 523 | 14 | 0 | 50 | 0 | 276 | 863 |
| other | 1 | 4 | 4 | 93 | 0 | 684 | 786 |
| boundary | 272 | 182 | 2 | 298 | 0 | 2399 | 3153 |
| unknown | 0 | 0 | 0 | 1 | 0 | 145 | 146 |

Provable with Verus and not proven: 340.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 359 | 32 | 0 | 20 | 44 | 0 | 0 | 28 | 0 | 0 | 0 | 254 | 6 | 743 |
| partly | 5 | 2 | 0 | 9 | 8 | 0 | 0 | 2 | 0 | 0 | 0 | 177 | 0 | 203 |
| model only | 0 | 2 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 24 | 101 | 0 | 0 | 4 | 8 | 2 | 0 | 281 | 1 | 427 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 32 | 0 | 1 | 41 | 558 | 37 | 2 | 35 | 180 | 120 | 2 | 2580 | 54 | 3642 |
| **all** | 401 | 37 | 1 | 95 | 712 | 37 | 2 | 69 | 188 | 122 | 2 | 3294 | 61 | 5021 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 470 | 14 | 0 | 50 | 0 | 272 | 806 |
| other | 1 | 5 | 4 | 93 | 0 | 705 | 808 |
| boundary | 272 | 184 | 2 | 283 | 0 | 2518 | 3259 |
| unknown | 0 | 0 | 0 | 1 | 0 | 147 | 148 |

Provable with Verus and not proven: 336.

## Quality of the ledger

Classes of shipped unsafe code: 2001 by machine (67 of them unknown), 3287 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1127, unsafe-extern 197, unsafe-fn 423, unsafe-impl 4.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 56, unsafe-block 3434, unsafe-extern 199, unsafe-fn 1704, unsafe-impl 11; 6968 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1102 | 0 | 0 | 0 | 0 | 0 | 1102 | 659 |
| mutation | 41 | 0 | 9 | 6 | 1 | 0 | 57 | 22 |
| pbt | 383 | 0 | 0 | 0 | 0 | 116 | 499 | 871 |
