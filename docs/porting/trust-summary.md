# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 65 | 278 | 70 | 283 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 497 | 20 | 12 | 517 | 509 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 86 | 0 | 0 | 86 | 86 |
| global-asm | 130 | 23 | 71 | 153 | 201 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 44 | 0 | 0 | 44 | 44 |
| tracked-assume-new | 203 | 0 | 1 | 203 | 204 |
| unchecked-attribute | 114 | 0 | 0 | 114 | 114 |
| unsafe-block | 2914 | 193 | 299 | 3107 | 3213 |
| unsafe-extern | 164 | 11 | 6 | 175 | 170 |
| unsafe-fn | 1569 | 109 | 70 | 1678 | 1639 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5740 | 422 | 737 | 6162 | 6477 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2914 | 193 | 299 | 3107 | 3213 |
| unsafe-extern | 164 | 11 | 6 | 175 | 170 |
| unsafe-fn | 1569 | 109 | 70 | 1678 | 1639 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4657 | 313 | 375 | 4970 | 5032 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 417 | 33 | 0 | 0 | 26 | 52 | 0 | 0 | 28 | 1 | 2 | 6 | 369 | 0 | 934 |
| partly | 9 | 1 | 0 | 0 | 2 | 7 | 0 | 0 | 2 | 0 | 4 | 0 | 149 | 0 | 174 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 81 | 0 | 0 | 9 | 10 | 1 | 6 | 318 | 0 | 458 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 1 | 21 | 510 | 38 | 2 | 34 | 193 | 125 | 2 | 2443 | 27 | 3398 |
| **all** | 433 | 37 | 1 | 1 | 76 | 651 | 38 | 2 | 73 | 204 | 132 | 14 | 3281 | 27 | 4970 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 539 | 14 | 0 | 48 | 0 | 161 | 762 |
| other | 3 | 4 | 4 | 81 | 0 | 732 | 824 |
| boundary | 392 | 156 | 2 | 329 | 0 | 2477 | 3356 |
| unknown | 0 | 0 | 0 | 0 | 0 | 28 | 28 |

Provable with Verus and not proven: 223.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 364 | 33 | 0 | 0 | 26 | 52 | 0 | 0 | 28 | 1 | 2 | 6 | 371 | 0 | 883 |
| partly | 8 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 0 | 4 | 0 | 151 | 0 | 176 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 81 | 0 | 0 | 9 | 10 | 1 | 6 | 305 | 0 | 445 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 1 | 27 | 519 | 38 | 2 | 34 | 193 | 125 | 2 | 2553 | 27 | 3522 |
| **all** | 378 | 37 | 1 | 1 | 82 | 661 | 38 | 2 | 73 | 204 | 132 | 14 | 3382 | 27 | 5032 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 485 | 13 | 0 | 48 | 0 | 149 | 695 |
| other | 3 | 5 | 4 | 81 | 0 | 748 | 841 |
| boundary | 395 | 158 | 2 | 316 | 0 | 2597 | 3468 |
| unknown | 0 | 0 | 0 | 0 | 0 | 28 | 28 |

Provable with Verus and not proven: 210.

## Quality of the ledger

Classes of shipped unsafe code: 1741 by machine (27 of them unknown), 3554 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1008, unsafe-extern 179, unsafe-fn 391, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1553, function type 56, unsafe-block 3414, unsafe-extern 181, unsafe-fn 1748, unsafe-impl 10; 6962 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1295 | 0 | 0 | 0 | 0 | 0 | 1295 | 801 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 48 |
| pbt | 409 | 0 | 0 | 0 | 0 | 123 | 532 | 927 |
