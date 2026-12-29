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
| global-asm | 129 | 23 | 71 | 152 | 200 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 44 | 0 | 0 | 44 | 44 |
| tracked-assume-new | 203 | 0 | 1 | 203 | 204 |
| unchecked-attribute | 109 | 0 | 0 | 109 | 109 |
| unsafe-block | 2902 | 192 | 299 | 3094 | 3201 |
| unsafe-extern | 159 | 11 | 6 | 170 | 165 |
| unsafe-fn | 1563 | 108 | 70 | 1671 | 1633 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5711 | 420 | 737 | 6131 | 6448 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2902 | 192 | 299 | 3094 | 3201 |
| unsafe-extern | 159 | 11 | 6 | 170 | 165 |
| unsafe-fn | 1563 | 108 | 70 | 1671 | 1633 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4634 | 311 | 375 | 4945 | 5009 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 411 | 33 | 0 | 0 | 26 | 52 | 0 | 0 | 28 | 1 | 2 | 6 | 359 | 0 | 918 |
| partly | 5 | 1 | 0 | 0 | 2 | 7 | 0 | 0 | 2 | 0 | 2 | 0 | 143 | 0 | 162 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 81 | 0 | 0 | 9 | 10 | 1 | 6 | 318 | 0 | 458 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 1 | 21 | 512 | 38 | 2 | 34 | 191 | 123 | 2 | 2449 | 26 | 3401 |
| **all** | 423 | 37 | 1 | 1 | 76 | 653 | 38 | 2 | 73 | 202 | 128 | 14 | 3271 | 26 | 4945 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 530 | 10 | 0 | 48 | 0 | 161 | 749 |
| other | 3 | 4 | 4 | 81 | 0 | 729 | 821 |
| boundary | 385 | 148 | 2 | 329 | 0 | 2484 | 3348 |
| unknown | 0 | 0 | 0 | 0 | 0 | 27 | 27 |

Provable with Verus and not proven: 219.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 359 | 33 | 0 | 0 | 26 | 52 | 0 | 0 | 28 | 1 | 2 | 6 | 361 | 0 | 868 |
| partly | 5 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 0 | 2 | 0 | 145 | 0 | 165 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 81 | 0 | 0 | 9 | 10 | 1 | 6 | 305 | 0 | 445 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 1 | 27 | 521 | 38 | 2 | 34 | 191 | 123 | 2 | 2559 | 26 | 3525 |
| **all** | 370 | 37 | 1 | 1 | 82 | 663 | 38 | 2 | 73 | 202 | 128 | 14 | 3372 | 26 | 5009 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 477 | 10 | 0 | 48 | 0 | 149 | 684 |
| other | 3 | 5 | 4 | 81 | 0 | 745 | 838 |
| boundary | 388 | 150 | 2 | 316 | 0 | 2604 | 3460 |
| unknown | 0 | 0 | 0 | 0 | 0 | 27 | 27 |

Provable with Verus and not proven: 207.

## Quality of the ledger

Classes of shipped unsafe code: 1732 by machine (26 of them unknown), 3538 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1012, unsafe-extern 174, unsafe-fn 396, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1552, function type 56, unsafe-block 3401, unsafe-extern 176, unsafe-fn 1741, unsafe-impl 10; 6936 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1295 | 0 | 0 | 0 | 0 | 0 | 1295 | 800 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 48 |
| pbt | 409 | 0 | 0 | 0 | 0 | 123 | 532 | 927 |
