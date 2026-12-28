# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 276 | 68 | 281 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 498 | 20 | 12 | 518 | 510 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 86 | 0 | 0 | 86 | 86 |
| global-asm | 136 | 23 | 71 | 159 | 207 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 44 | 0 | 0 | 44 | 44 |
| tracked-assume-new | 204 | 0 | 1 | 204 | 205 |
| unchecked-attribute | 109 | 0 | 0 | 109 | 109 |
| unsafe-block | 2873 | 196 | 309 | 3069 | 3182 |
| unsafe-extern | 172 | 11 | 8 | 183 | 180 |
| unsafe-fn | 1522 | 109 | 71 | 1631 | 1593 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5663 | 423 | 748 | 6086 | 6411 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2873 | 196 | 309 | 3069 | 3182 |
| unsafe-extern | 172 | 11 | 8 | 183 | 180 |
| unsafe-fn | 1522 | 109 | 71 | 1631 | 1593 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4577 | 316 | 388 | 4893 | 4965 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 411 | 32 | 0 | 0 | 26 | 51 | 0 | 0 | 28 | 1 | 2 | 5 | 351 | 0 | 907 |
| partly | 5 | 2 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 0 | 2 | 1 | 143 | 0 | 165 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 82 | 0 | 0 | 9 | 11 | 1 | 6 | 318 | 0 | 460 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 1 | 21 | 529 | 38 | 2 | 34 | 182 | 118 | 2 | 2425 | 1 | 3355 |
| **all** | 423 | 37 | 1 | 1 | 76 | 671 | 38 | 2 | 73 | 194 | 123 | 14 | 3239 | 1 | 4893 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 527 | 13 | 0 | 48 | 0 | 177 | 765 |
| other | 3 | 4 | 4 | 83 | 0 | 731 | 825 |
| boundary | 377 | 148 | 2 | 329 | 0 | 2446 | 3302 |
| unknown | 0 | 0 | 0 | 0 | 0 | 1 | 1 |

Provable with Verus and not proven: 238.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 359 | 32 | 0 | 0 | 26 | 51 | 0 | 0 | 28 | 1 | 2 | 5 | 353 | 0 | 857 |
| partly | 5 | 2 | 0 | 0 | 2 | 9 | 0 | 0 | 2 | 0 | 2 | 1 | 145 | 0 | 168 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 82 | 0 | 0 | 9 | 11 | 1 | 6 | 305 | 0 | 447 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 1 | 27 | 544 | 38 | 2 | 34 | 182 | 118 | 2 | 2537 | 1 | 3487 |
| **all** | 370 | 37 | 1 | 1 | 82 | 687 | 38 | 2 | 73 | 194 | 123 | 14 | 3342 | 1 | 4965 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 474 | 13 | 0 | 48 | 0 | 171 | 706 |
| other | 3 | 5 | 4 | 83 | 0 | 749 | 844 |
| boundary | 380 | 150 | 2 | 316 | 0 | 2566 | 3414 |
| unknown | 0 | 0 | 0 | 0 | 0 | 1 | 1 |

Provable with Verus and not proven: 232.

## Quality of the ledger

Classes of shipped unsafe code: 1747 by machine (1 of them unknown), 3484 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1031, unsafe-extern 189, unsafe-fn 396, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1572, function type 55, unsafe-block 3386, unsafe-extern 191, unsafe-fn 1702, unsafe-impl 10; 6916 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1086 | 0 | 0 | 0 | 0 | 0 | 1086 | 647 |
| mutation | 41 | 0 | 9 | 6 | 1 | 0 | 57 | 22 |
| pbt | 409 | 0 | 0 | 0 | 0 | 124 | 533 | 930 |
