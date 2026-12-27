# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 275 | 68 | 280 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 487 | 20 | 12 | 507 | 499 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 87 | 0 | 0 | 87 | 87 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 44 | 0 | 0 | 44 | 44 |
| tracked-assume-new | 193 | 0 | 1 | 193 | 194 |
| unchecked-attribute | 107 | 0 | 0 | 107 | 107 |
| unsafe-block | 2877 | 197 | 312 | 3074 | 3189 |
| unsafe-extern | 172 | 11 | 8 | 183 | 180 |
| unsafe-fn | 1521 | 109 | 71 | 1630 | 1592 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5650 | 424 | 750 | 6074 | 6400 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2877 | 197 | 312 | 3074 | 3189 |
| unsafe-extern | 172 | 11 | 8 | 183 | 180 |
| unsafe-fn | 1521 | 109 | 71 | 1630 | 1592 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4580 | 317 | 391 | 4897 | 4971 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 411 | 32 | 0 | 0 | 29 | 50 | 0 | 0 | 28 | 2 | 2 | 5 | 348 | 0 | 907 |
| partly | 5 | 2 | 0 | 0 | 2 | 5 | 0 | 0 | 2 | 0 | 2 | 2 | 139 | 0 | 159 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 30 | 81 | 0 | 0 | 6 | 11 | 2 | 7 | 318 | 0 | 462 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 11 | 0 | 1 | 1 | 36 | 535 | 38 | 2 | 32 | 183 | 116 | 2 | 2406 | 0 | 3363 |
| **all** | 433 | 37 | 1 | 1 | 98 | 672 | 38 | 2 | 68 | 196 | 122 | 16 | 3213 | 0 | 4897 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 526 | 12 | 0 | 50 | 0 | 238 | 826 |
| other | 3 | 3 | 4 | 80 | 0 | 697 | 787 |
| boundary | 378 | 144 | 2 | 332 | 0 | 2397 | 3253 |
| unknown | 0 | 0 | 0 | 0 | 0 | 31 | 31 |

Provable with Verus and not proven: 300.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 359 | 32 | 0 | 0 | 29 | 50 | 0 | 0 | 28 | 2 | 2 | 5 | 348 | 2 | 857 |
| partly | 5 | 2 | 0 | 0 | 2 | 6 | 0 | 0 | 2 | 0 | 2 | 2 | 141 | 0 | 162 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 30 | 81 | 0 | 0 | 6 | 11 | 2 | 7 | 305 | 0 | 449 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 12 | 0 | 1 | 1 | 42 | 550 | 38 | 2 | 32 | 183 | 116 | 2 | 2518 | 0 | 3497 |
| **all** | 382 | 37 | 1 | 1 | 104 | 688 | 38 | 2 | 68 | 196 | 122 | 16 | 3314 | 2 | 4971 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 475 | 12 | 0 | 50 | 0 | 234 | 771 |
| other | 3 | 4 | 4 | 80 | 0 | 715 | 806 |
| boundary | 379 | 146 | 2 | 319 | 0 | 2514 | 3360 |
| unknown | 0 | 0 | 0 | 0 | 0 | 34 | 34 |

Provable with Verus and not proven: 296.

## Quality of the ledger

Classes of shipped unsafe code: 1800 by machine (2 of them unknown), 3438 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1055, unsafe-extern 189, unsafe-fn 401, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3395, unsafe-extern 191, unsafe-fn 1702, unsafe-impl 10; 6917 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1087 | 0 | 0 | 0 | 0 | 0 | 1087 | 647 |
| mutation | 41 | 0 | 9 | 6 | 1 | 0 | 57 | 22 |
| pbt | 405 | 0 | 0 | 0 | 0 | 116 | 521 | 924 |
