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
| global-asm | 130 | 23 | 71 | 153 | 201 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 44 | 0 | 0 | 44 | 44 |
| tracked-assume-new | 204 | 0 | 1 | 204 | 205 |
| unchecked-attribute | 109 | 0 | 0 | 109 | 109 |
| unsafe-block | 2904 | 192 | 305 | 3096 | 3209 |
| unsafe-extern | 164 | 11 | 8 | 175 | 172 |
| unsafe-fn | 1564 | 108 | 70 | 1672 | 1634 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5722 | 420 | 745 | 6142 | 6467 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2904 | 192 | 305 | 3096 | 3209 |
| unsafe-extern | 164 | 11 | 8 | 175 | 172 |
| unsafe-fn | 1564 | 108 | 70 | 1672 | 1634 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4642 | 311 | 383 | 4953 | 5025 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 411 | 33 | 0 | 0 | 26 | 51 | 0 | 0 | 28 | 1 | 2 | 5 | 358 | 0 | 915 |
| partly | 5 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 0 | 2 | 1 | 144 | 0 | 165 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 82 | 0 | 0 | 9 | 10 | 1 | 6 | 318 | 0 | 459 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 1 | 21 | 512 | 38 | 2 | 34 | 191 | 123 | 2 | 2455 | 27 | 3408 |
| **all** | 423 | 37 | 1 | 1 | 76 | 654 | 38 | 2 | 73 | 202 | 128 | 14 | 3277 | 27 | 4953 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 528 | 12 | 0 | 48 | 0 | 161 | 749 |
| other | 3 | 4 | 4 | 82 | 0 | 734 | 827 |
| boundary | 384 | 149 | 2 | 329 | 0 | 2485 | 3349 |
| unknown | 0 | 0 | 0 | 0 | 0 | 28 | 28 |

Provable with Verus and not proven: 221.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 359 | 33 | 0 | 0 | 26 | 51 | 0 | 0 | 28 | 1 | 2 | 5 | 360 | 0 | 865 |
| partly | 5 | 1 | 0 | 0 | 2 | 9 | 0 | 0 | 2 | 0 | 2 | 1 | 146 | 0 | 168 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 82 | 0 | 0 | 9 | 10 | 1 | 6 | 305 | 0 | 446 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 1 | 27 | 527 | 38 | 2 | 34 | 191 | 123 | 2 | 2567 | 27 | 3540 |
| **all** | 370 | 37 | 1 | 1 | 82 | 670 | 38 | 2 | 73 | 202 | 128 | 14 | 3380 | 27 | 5025 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 475 | 12 | 0 | 48 | 0 | 155 | 690 |
| other | 3 | 5 | 4 | 82 | 0 | 752 | 846 |
| boundary | 387 | 151 | 2 | 316 | 0 | 2605 | 3461 |
| unknown | 0 | 0 | 0 | 0 | 0 | 28 | 28 |

Provable with Verus and not proven: 215.

## Quality of the ledger

Classes of shipped unsafe code: 1747 by machine (27 of them unknown), 3539 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1018, unsafe-extern 181, unsafe-fn 396, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1555, function type 56, unsafe-block 3409, unsafe-extern 183, unsafe-fn 1742, unsafe-impl 10; 6955 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1295 | 0 | 0 | 0 | 0 | 0 | 1295 | 802 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 48 |
| pbt | 409 | 0 | 0 | 0 | 0 | 124 | 533 | 929 |
