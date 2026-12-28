# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 276 | 68 | 281 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 500 | 20 | 12 | 520 | 512 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 87 | 0 | 0 | 87 | 87 |
| global-asm | 136 | 23 | 71 | 159 | 207 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 44 | 0 | 0 | 44 | 44 |
| tracked-assume-new | 202 | 0 | 1 | 202 | 203 |
| unchecked-attribute | 109 | 0 | 0 | 109 | 109 |
| unsafe-block | 2872 | 196 | 309 | 3068 | 3181 |
| unsafe-extern | 172 | 11 | 8 | 183 | 180 |
| unsafe-fn | 1520 | 109 | 71 | 1629 | 1591 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5661 | 423 | 748 | 6084 | 6409 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2872 | 196 | 309 | 3068 | 3181 |
| unsafe-extern | 172 | 11 | 8 | 183 | 180 |
| unsafe-fn | 1520 | 109 | 71 | 1629 | 1591 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4574 | 316 | 388 | 4890 | 4962 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 411 | 32 | 0 | 0 | 26 | 50 | 0 | 0 | 28 | 1 | 2 | 5 | 358 | 0 | 913 |
| partly | 5 | 2 | 0 | 0 | 2 | 7 | 0 | 0 | 2 | 0 | 2 | 1 | 133 | 0 | 154 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 31 | 82 | 0 | 0 | 9 | 11 | 1 | 6 | 317 | 0 | 464 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 1 | 21 | 529 | 38 | 2 | 34 | 182 | 116 | 2 | 2425 | 1 | 3353 |
| **all** | 423 | 37 | 1 | 1 | 81 | 669 | 38 | 2 | 73 | 194 | 121 | 14 | 3235 | 1 | 4890 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 526 | 12 | 0 | 48 | 0 | 177 | 763 |
| other | 3 | 4 | 4 | 83 | 0 | 731 | 825 |
| boundary | 384 | 138 | 2 | 333 | 0 | 2444 | 3301 |
| unknown | 0 | 0 | 0 | 0 | 0 | 1 | 1 |

Provable with Verus and not proven: 237.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 359 | 32 | 0 | 0 | 26 | 50 | 0 | 0 | 28 | 1 | 2 | 5 | 360 | 0 | 863 |
| partly | 5 | 2 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 0 | 2 | 1 | 135 | 0 | 157 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 31 | 82 | 0 | 0 | 9 | 11 | 1 | 6 | 304 | 0 | 451 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 1 | 27 | 544 | 38 | 2 | 34 | 182 | 116 | 2 | 2537 | 1 | 3485 |
| **all** | 370 | 37 | 1 | 1 | 87 | 685 | 38 | 2 | 73 | 194 | 121 | 14 | 3338 | 1 | 4962 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 473 | 12 | 0 | 48 | 0 | 171 | 704 |
| other | 3 | 5 | 4 | 83 | 0 | 749 | 844 |
| boundary | 387 | 140 | 2 | 320 | 0 | 2564 | 3413 |
| unknown | 0 | 0 | 0 | 0 | 0 | 1 | 1 |

Provable with Verus and not proven: 231.

## Quality of the ledger

Classes of shipped unsafe code: 1747 by machine (1 of them unknown), 3481 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1034, unsafe-extern 189, unsafe-fn 397, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1572, function type 55, unsafe-block 3386, unsafe-extern 191, unsafe-fn 1701, unsafe-impl 10; 6915 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1086 | 0 | 0 | 0 | 0 | 0 | 1086 | 647 |
| mutation | 41 | 0 | 9 | 6 | 1 | 0 | 57 | 22 |
| pbt | 413 | 0 | 0 | 0 | 0 | 121 | 534 | 939 |
