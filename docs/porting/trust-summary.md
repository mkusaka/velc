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
| global-asm | 128 | 23 | 71 | 151 | 199 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 44 | 0 | 0 | 44 | 44 |
| tracked-assume-new | 203 | 0 | 1 | 203 | 204 |
| unchecked-attribute | 109 | 0 | 0 | 109 | 109 |
| unsafe-block | 2882 | 194 | 307 | 3076 | 3189 |
| unsafe-extern | 164 | 11 | 8 | 175 | 172 |
| unsafe-fn | 1543 | 109 | 71 | 1652 | 1614 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5675 | 423 | 748 | 6098 | 6423 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2882 | 194 | 307 | 3076 | 3189 |
| unsafe-extern | 164 | 11 | 8 | 175 | 172 |
| unsafe-fn | 1543 | 109 | 71 | 1652 | 1614 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4599 | 314 | 386 | 4913 | 4985 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 411 | 33 | 0 | 0 | 26 | 52 | 0 | 0 | 28 | 1 | 2 | 6 | 358 | 0 | 917 |
| partly | 5 | 1 | 0 | 0 | 2 | 7 | 0 | 0 | 2 | 0 | 2 | 0 | 144 | 0 | 163 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 81 | 0 | 0 | 9 | 10 | 1 | 6 | 318 | 0 | 458 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 1 | 21 | 511 | 38 | 2 | 34 | 191 | 123 | 2 | 2441 | 3 | 3369 |
| **all** | 423 | 37 | 1 | 1 | 76 | 652 | 38 | 2 | 73 | 202 | 128 | 14 | 3263 | 3 | 4913 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 530 | 10 | 0 | 48 | 0 | 162 | 750 |
| other | 3 | 4 | 4 | 81 | 0 | 732 | 824 |
| boundary | 384 | 149 | 2 | 329 | 0 | 2472 | 3336 |
| unknown | 0 | 0 | 0 | 0 | 0 | 3 | 3 |

Provable with Verus and not proven: 220.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 359 | 33 | 0 | 0 | 26 | 52 | 0 | 0 | 28 | 1 | 2 | 6 | 360 | 0 | 867 |
| partly | 5 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 0 | 2 | 0 | 146 | 0 | 166 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 81 | 0 | 0 | 9 | 10 | 1 | 6 | 305 | 0 | 445 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 1 | 27 | 526 | 38 | 2 | 34 | 191 | 123 | 2 | 2553 | 3 | 3501 |
| **all** | 370 | 37 | 1 | 1 | 82 | 668 | 38 | 2 | 73 | 202 | 128 | 14 | 3366 | 3 | 4985 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 477 | 10 | 0 | 48 | 0 | 156 | 691 |
| other | 3 | 5 | 4 | 81 | 0 | 750 | 843 |
| boundary | 387 | 151 | 2 | 316 | 0 | 2592 | 3448 |
| unknown | 0 | 0 | 0 | 0 | 0 | 3 | 3 |

Provable with Verus and not proven: 214.

## Quality of the ledger

Classes of shipped unsafe code: 1711 by machine (3 of them unknown), 3538 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1019, unsafe-extern 181, unsafe-fn 397, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1556, function type 56, unsafe-block 3391, unsafe-extern 183, unsafe-fn 1723, unsafe-impl 10; 6919 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1295 | 0 | 0 | 0 | 0 | 0 | 1295 | 800 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 48 |
| pbt | 409 | 0 | 0 | 0 | 0 | 123 | 532 | 927 |
