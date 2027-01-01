# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 69 | 285 | 74 | 290 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 529 | 32 | 20 | 561 | 549 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 50 | 0 | 0 | 50 | 50 |
| global-asm | 137 | 23 | 73 | 160 | 210 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 45 | 0 | 0 | 45 | 45 |
| tracked-assume-new | 164 | 0 | 1 | 164 | 165 |
| unchecked-attribute | 360 | 18 | 12 | 378 | 372 |
| unsafe-block | 2961 | 188 | 323 | 3149 | 3284 |
| unsafe-extern | 162 | 11 | 7 | 173 | 169 |
| unsafe-fn | 1609 | 100 | 78 | 1709 | 1687 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 6036 | 442 | 799 | 6478 | 6835 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2961 | 188 | 323 | 3149 | 3284 |
| unsafe-extern | 162 | 11 | 7 | 173 | 169 |
| unsafe-fn | 1609 | 100 | 78 | 1709 | 1687 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4742 | 299 | 408 | 5041 | 5150 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; ghost, no-decreases: 1; ghost, unchecked-attribute: 1; ghost, unsafe-block: 2; ghost, unsafe-fn: 1; kani, unsafe-block: 2; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 468 | 33 | 0 | 1 | 26 | 55 | 0 | 0 | 27 | 2 | 2 | 6 | 501 | 19 | 1140 |
| partly | 5 | 1 | 0 | 0 | 2 | 7 | 0 | 0 | 2 | 11 | 4 | 0 | 161 | 8 | 201 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 5 | 1 | 0 | 2 | 29 | 85 | 0 | 0 | 9 | 13 | 2 | 5 | 326 | 2 | 479 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 0 | 16 | 489 | 38 | 2 | 36 | 197 | 132 | 2 | 2230 | 72 | 3216 |
| **all** | 479 | 37 | 1 | 3 | 74 | 636 | 38 | 2 | 74 | 223 | 140 | 13 | 3220 | 101 | 5041 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 615 | 10 | 0 | 47 | 0 | 132 | 804 |
| other | 4 | 13 | 3 | 83 | 0 | 733 | 836 |
| boundary | 521 | 170 | 2 | 347 | 0 | 2273 | 3313 |
| unknown | 0 | 8 | 0 | 2 | 0 | 78 | 88 |

Provable with Verus and not proven: 189.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 442 | 33 | 0 | 1 | 26 | 55 | 0 | 0 | 27 | 2 | 2 | 6 | 506 | 20 | 1120 |
| partly | 6 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 11 | 4 | 0 | 160 | 8 | 202 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 5 | 1 | 0 | 2 | 29 | 85 | 0 | 0 | 9 | 13 | 2 | 5 | 323 | 3 | 477 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 0 | 22 | 500 | 38 | 2 | 36 | 197 | 132 | 2 | 2344 | 72 | 3346 |
| **all** | 453 | 37 | 1 | 3 | 80 | 648 | 38 | 2 | 74 | 223 | 140 | 13 | 3335 | 103 | 5150 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 589 | 10 | 0 | 47 | 0 | 120 | 766 |
| other | 4 | 15 | 3 | 83 | 0 | 752 | 857 |
| boundary | 527 | 169 | 2 | 344 | 0 | 2396 | 3438 |
| unknown | 0 | 8 | 0 | 3 | 0 | 78 | 89 |

Provable with Verus and not proven: 177.

## Quality of the ledger

Classes of shipped unsafe code: 1727 by machine (105 of them unknown), 3672 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 970, unsafe-extern 178, unsafe-fn 375, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1640, function type 56, unsafe-block 3484, unsafe-extern 180, unsafe-fn 1788, unsafe-impl 10; 7158 in all.

Rust files in no unit: none.

Assembly files: 68. 64 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1303 | 0 | 0 | 0 | 0 | 0 | 1303 | 813 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 45 |
| pbt | 421 | 0 | 0 | 0 | 0 | 163 | 584 | 961 |
