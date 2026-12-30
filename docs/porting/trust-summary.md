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
| tracked-assume-new | 201 | 0 | 1 | 201 | 202 |
| unchecked-attribute | 111 | 0 | 0 | 111 | 111 |
| unsafe-block | 2886 | 192 | 299 | 3078 | 3185 |
| unsafe-extern | 164 | 11 | 6 | 175 | 170 |
| unsafe-fn | 1565 | 108 | 70 | 1673 | 1635 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5703 | 420 | 737 | 6123 | 6440 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2886 | 192 | 299 | 3078 | 3185 |
| unsafe-extern | 164 | 11 | 6 | 175 | 170 |
| unsafe-fn | 1565 | 108 | 70 | 1673 | 1635 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4625 | 311 | 375 | 4936 | 5000 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 411 | 33 | 0 | 0 | 26 | 53 | 0 | 0 | 28 | 1 | 2 | 6 | 360 | 0 | 920 |
| partly | 5 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 0 | 2 | 0 | 144 | 0 | 164 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 81 | 0 | 0 | 9 | 10 | 1 | 6 | 318 | 0 | 458 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 1 | 21 | 494 | 38 | 2 | 34 | 191 | 123 | 2 | 2454 | 26 | 3388 |
| **all** | 423 | 37 | 1 | 1 | 76 | 637 | 38 | 2 | 73 | 202 | 128 | 14 | 3278 | 26 | 4936 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 531 | 11 | 0 | 48 | 0 | 143 | 733 |
| other | 3 | 4 | 4 | 81 | 0 | 734 | 826 |
| boundary | 386 | 149 | 2 | 329 | 0 | 2484 | 3350 |
| unknown | 0 | 0 | 0 | 0 | 0 | 27 | 27 |

Provable with Verus and not proven: 202.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 359 | 33 | 0 | 0 | 26 | 53 | 0 | 0 | 28 | 1 | 2 | 6 | 362 | 0 | 870 |
| partly | 5 | 1 | 0 | 0 | 2 | 9 | 0 | 0 | 2 | 0 | 2 | 0 | 146 | 0 | 167 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 81 | 0 | 0 | 9 | 10 | 1 | 6 | 305 | 0 | 445 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 1 | 27 | 503 | 38 | 2 | 34 | 191 | 123 | 2 | 2564 | 26 | 3512 |
| **all** | 370 | 37 | 1 | 1 | 82 | 647 | 38 | 2 | 73 | 202 | 128 | 14 | 3379 | 26 | 5000 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 478 | 11 | 0 | 48 | 0 | 131 | 668 |
| other | 3 | 5 | 4 | 81 | 0 | 750 | 843 |
| boundary | 389 | 151 | 2 | 316 | 0 | 2604 | 3462 |
| unknown | 0 | 0 | 0 | 0 | 0 | 27 | 27 |

Provable with Verus and not proven: 190.

## Quality of the ledger

Classes of shipped unsafe code: 1720 by machine (26 of them unknown), 3540 by reading, 51 after an attempted proof.

No safety condition is written: unsafe-block 994, unsafe-extern 179, unsafe-fn 394, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1553, function type 56, unsafe-block 3385, unsafe-extern 181, unsafe-fn 1743, unsafe-impl 10; 6928 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1295 | 0 | 0 | 0 | 0 | 0 | 1295 | 800 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 48 |
| pbt | 409 | 0 | 0 | 0 | 0 | 123 | 532 | 927 |
