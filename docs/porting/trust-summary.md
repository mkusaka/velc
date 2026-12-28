# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 65 | 278 | 70 | 283 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 498 | 20 | 12 | 518 | 510 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 86 | 0 | 0 | 86 | 86 |
| global-asm | 136 | 23 | 71 | 159 | 207 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 44 | 0 | 0 | 44 | 44 |
| tracked-assume-new | 204 | 0 | 1 | 204 | 205 |
| unchecked-attribute | 109 | 0 | 0 | 109 | 109 |
| unsafe-block | 2894 | 196 | 309 | 3090 | 3203 |
| unsafe-extern | 171 | 11 | 8 | 182 | 179 |
| unsafe-fn | 1537 | 109 | 71 | 1646 | 1608 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5698 | 425 | 750 | 6123 | 6448 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2894 | 196 | 309 | 3090 | 3203 |
| unsafe-extern | 171 | 11 | 8 | 182 | 179 |
| unsafe-fn | 1537 | 109 | 71 | 1646 | 1608 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4612 | 316 | 388 | 4928 | 5000 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 411 | 33 | 0 | 0 | 26 | 51 | 0 | 0 | 28 | 1 | 2 | 5 | 358 | 0 | 915 |
| partly | 5 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 0 | 2 | 1 | 144 | 0 | 165 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 82 | 0 | 0 | 9 | 10 | 1 | 6 | 318 | 0 | 459 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 1 | 21 | 530 | 38 | 2 | 34 | 191 | 123 | 2 | 2436 | 3 | 3383 |
| **all** | 423 | 37 | 1 | 1 | 76 | 672 | 38 | 2 | 73 | 202 | 128 | 14 | 3258 | 3 | 4928 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 528 | 12 | 0 | 48 | 0 | 177 | 765 |
| other | 3 | 4 | 4 | 82 | 0 | 743 | 836 |
| boundary | 384 | 149 | 2 | 329 | 0 | 2460 | 3324 |
| unknown | 0 | 0 | 0 | 0 | 0 | 3 | 3 |

Provable with Verus and not proven: 237.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 359 | 33 | 0 | 0 | 26 | 51 | 0 | 0 | 28 | 1 | 2 | 5 | 360 | 0 | 865 |
| partly | 5 | 1 | 0 | 0 | 2 | 9 | 0 | 0 | 2 | 0 | 2 | 1 | 146 | 0 | 168 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 82 | 0 | 0 | 9 | 10 | 1 | 6 | 305 | 0 | 446 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 1 | 27 | 545 | 38 | 2 | 34 | 191 | 123 | 2 | 2548 | 3 | 3515 |
| **all** | 370 | 37 | 1 | 1 | 82 | 688 | 38 | 2 | 73 | 202 | 128 | 14 | 3361 | 3 | 5000 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 475 | 12 | 0 | 48 | 0 | 171 | 706 |
| other | 3 | 5 | 4 | 82 | 0 | 761 | 855 |
| boundary | 387 | 151 | 2 | 316 | 0 | 2580 | 3436 |
| unknown | 0 | 0 | 0 | 0 | 0 | 3 | 3 |

Provable with Verus and not proven: 231.

## Quality of the ledger

Classes of shipped unsafe code: 1745 by machine (3 of them unknown), 3521 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1033, unsafe-extern 188, unsafe-fn 397, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1568, function type 56, unsafe-block 3407, unsafe-extern 190, unsafe-fn 1717, unsafe-impl 10; 6948 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1295 | 0 | 0 | 0 | 0 | 0 | 1295 | 802 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 48 |
| pbt | 409 | 0 | 0 | 0 | 0 | 124 | 533 | 929 |
