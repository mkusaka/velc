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
| unchecked-attribute | 109 | 0 | 0 | 109 | 109 |
| unsafe-block | 2873 | 197 | 312 | 3070 | 3185 |
| unsafe-extern | 172 | 11 | 8 | 183 | 180 |
| unsafe-fn | 1521 | 109 | 71 | 1630 | 1592 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5648 | 424 | 750 | 6072 | 6398 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2873 | 197 | 312 | 3070 | 3185 |
| unsafe-extern | 172 | 11 | 8 | 183 | 180 |
| unsafe-fn | 1521 | 109 | 71 | 1630 | 1592 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4576 | 317 | 391 | 4893 | 4967 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 411 | 32 | 0 | 0 | 29 | 50 | 0 | 0 | 28 | 2 | 2 | 5 | 352 | 0 | 911 |
| partly | 5 | 2 | 0 | 0 | 2 | 5 | 0 | 0 | 2 | 0 | 2 | 2 | 139 | 0 | 159 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 30 | 81 | 0 | 0 | 6 | 11 | 2 | 7 | 318 | 0 | 462 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 26 | 534 | 38 | 2 | 30 | 183 | 116 | 2 | 2412 | 0 | 3355 |
| **all** | 432 | 37 | 1 | 1 | 88 | 671 | 38 | 2 | 66 | 196 | 122 | 16 | 3223 | 0 | 4893 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 526 | 12 | 0 | 50 | 0 | 225 | 813 |
| other | 3 | 3 | 4 | 80 | 0 | 698 | 788 |
| boundary | 382 | 144 | 2 | 332 | 0 | 2403 | 3263 |
| unknown | 0 | 0 | 0 | 0 | 0 | 29 | 29 |

Provable with Verus and not proven: 287.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 359 | 32 | 0 | 0 | 29 | 50 | 0 | 0 | 28 | 2 | 2 | 5 | 352 | 2 | 861 |
| partly | 5 | 2 | 0 | 0 | 2 | 6 | 0 | 0 | 2 | 0 | 2 | 2 | 141 | 0 | 162 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 30 | 81 | 0 | 0 | 6 | 11 | 2 | 7 | 305 | 0 | 449 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 11 | 0 | 1 | 1 | 32 | 549 | 38 | 2 | 30 | 183 | 116 | 2 | 2524 | 0 | 3489 |
| **all** | 381 | 37 | 1 | 1 | 94 | 687 | 38 | 2 | 66 | 196 | 122 | 16 | 3324 | 2 | 4967 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 475 | 12 | 0 | 50 | 0 | 221 | 758 |
| other | 3 | 4 | 4 | 80 | 0 | 716 | 807 |
| boundary | 383 | 146 | 2 | 319 | 0 | 2520 | 3370 |
| unknown | 0 | 0 | 0 | 0 | 0 | 32 | 32 |

Provable with Verus and not proven: 283.

## Quality of the ledger

Classes of shipped unsafe code: 1786 by machine (2 of them unknown), 3448 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1052, unsafe-extern 189, unsafe-fn 400, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3391, unsafe-extern 191, unsafe-fn 1702, unsafe-impl 10; 6913 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1087 | 0 | 0 | 0 | 0 | 0 | 1087 | 647 |
| mutation | 41 | 0 | 9 | 6 | 1 | 0 | 57 | 22 |
| pbt | 405 | 0 | 0 | 0 | 0 | 116 | 521 | 924 |
