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
| unchecked-attribute | 109 | 0 | 0 | 109 | 109 |
| unsafe-block | 2905 | 192 | 299 | 3097 | 3204 |
| unsafe-extern | 164 | 11 | 6 | 175 | 170 |
| unsafe-fn | 1566 | 108 | 70 | 1674 | 1636 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5723 | 420 | 737 | 6143 | 6460 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2905 | 192 | 299 | 3097 | 3204 |
| unsafe-extern | 164 | 11 | 6 | 175 | 170 |
| unsafe-fn | 1566 | 108 | 70 | 1674 | 1636 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4645 | 311 | 375 | 4956 | 5020 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 411 | 33 | 0 | 0 | 26 | 52 | 0 | 0 | 28 | 1 | 2 | 6 | 359 | 0 | 918 |
| partly | 5 | 1 | 0 | 0 | 2 | 7 | 0 | 0 | 2 | 0 | 2 | 0 | 143 | 0 | 162 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 81 | 0 | 0 | 9 | 10 | 1 | 6 | 318 | 0 | 458 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 1 | 21 | 512 | 38 | 2 | 34 | 191 | 123 | 2 | 2444 | 42 | 3412 |
| **all** | 423 | 37 | 1 | 1 | 76 | 653 | 38 | 2 | 73 | 202 | 128 | 14 | 3266 | 42 | 4956 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 530 | 10 | 0 | 48 | 0 | 161 | 749 |
| other | 3 | 4 | 4 | 81 | 0 | 734 | 826 |
| boundary | 385 | 148 | 2 | 329 | 0 | 2474 | 3338 |
| unknown | 0 | 0 | 0 | 0 | 0 | 43 | 43 |

Provable with Verus and not proven: 219.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 359 | 33 | 0 | 0 | 26 | 52 | 0 | 0 | 28 | 1 | 2 | 6 | 361 | 0 | 868 |
| partly | 5 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 0 | 2 | 0 | 145 | 0 | 165 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 81 | 0 | 0 | 9 | 10 | 1 | 6 | 305 | 0 | 445 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 1 | 27 | 521 | 38 | 2 | 34 | 191 | 123 | 2 | 2554 | 42 | 3536 |
| **all** | 370 | 37 | 1 | 1 | 82 | 663 | 38 | 2 | 73 | 202 | 128 | 14 | 3367 | 42 | 5020 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 477 | 10 | 0 | 48 | 0 | 149 | 684 |
| other | 3 | 5 | 4 | 81 | 0 | 750 | 843 |
| boundary | 388 | 150 | 2 | 316 | 0 | 2594 | 3450 |
| unknown | 0 | 0 | 0 | 0 | 0 | 43 | 43 |

Provable with Verus and not proven: 207.

## Quality of the ledger

Classes of shipped unsafe code: 1743 by machine (42 of them unknown), 3538 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1008, unsafe-extern 179, unsafe-fn 395, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1553, function type 56, unsafe-block 3404, unsafe-extern 181, unsafe-fn 1744, unsafe-impl 10; 6948 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1295 | 0 | 0 | 0 | 0 | 0 | 1295 | 800 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 48 |
| pbt | 409 | 0 | 0 | 0 | 0 | 123 | 532 | 927 |
