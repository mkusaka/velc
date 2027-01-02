# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 69 | 284 | 74 | 289 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 529 | 33 | 21 | 562 | 550 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 41 | 0 | 0 | 41 | 41 |
| global-asm | 137 | 23 | 73 | 160 | 210 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 45 | 0 | 0 | 45 | 45 |
| tracked-assume-new | 152 | 0 | 1 | 152 | 153 |
| unchecked-attribute | 366 | 18 | 12 | 384 | 378 |
| unsafe-block | 2952 | 187 | 326 | 3139 | 3278 |
| unsafe-extern | 162 | 11 | 7 | 173 | 169 |
| unsafe-fn | 1607 | 98 | 82 | 1705 | 1689 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 6010 | 440 | 806 | 6450 | 6816 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2952 | 187 | 326 | 3139 | 3278 |
| unsafe-extern | 162 | 11 | 7 | 173 | 169 |
| unsafe-fn | 1607 | 98 | 82 | 1705 | 1689 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4731 | 296 | 415 | 5027 | 5146 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; ghost, no-decreases: 1; ghost, unchecked-attribute: 1; ghost, unsafe-block: 14; ghost, unsafe-fn: 4; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 472 | 33 | 0 | 1 | 26 | 55 | 0 | 0 | 27 | 2 | 2 | 6 | 505 | 19 | 1148 |
| partly | 5 | 1 | 0 | 0 | 2 | 7 | 0 | 0 | 2 | 11 | 4 | 0 | 161 | 8 | 201 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 5 | 1 | 0 | 2 | 29 | 85 | 0 | 0 | 9 | 13 | 2 | 5 | 327 | 2 | 480 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 0 | 16 | 489 | 38 | 2 | 36 | 197 | 132 | 2 | 2207 | 72 | 3193 |
| **all** | 483 | 37 | 1 | 3 | 74 | 636 | 38 | 2 | 74 | 223 | 140 | 13 | 3202 | 101 | 5027 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 625 | 10 | 0 | 47 | 0 | 132 | 814 |
| other | 4 | 13 | 3 | 83 | 0 | 733 | 836 |
| boundary | 519 | 170 | 2 | 348 | 0 | 2250 | 3289 |
| unknown | 0 | 8 | 0 | 2 | 0 | 78 | 88 |

Provable with Verus and not proven: 189.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 444 | 33 | 0 | 1 | 26 | 55 | 0 | 0 | 27 | 2 | 2 | 6 | 510 | 20 | 1126 |
| partly | 6 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 11 | 4 | 0 | 160 | 8 | 202 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 5 | 1 | 0 | 2 | 29 | 85 | 0 | 0 | 9 | 13 | 2 | 5 | 322 | 3 | 476 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 0 | 22 | 500 | 38 | 2 | 36 | 197 | 132 | 2 | 2334 | 73 | 3337 |
| **all** | 455 | 37 | 1 | 3 | 80 | 648 | 38 | 2 | 74 | 223 | 140 | 13 | 3328 | 104 | 5146 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 597 | 10 | 0 | 47 | 0 | 120 | 774 |
| other | 4 | 15 | 3 | 83 | 0 | 752 | 857 |
| boundary | 525 | 169 | 2 | 343 | 0 | 2386 | 3425 |
| unknown | 0 | 8 | 0 | 3 | 0 | 79 | 90 |

Provable with Verus and not proven: 177.

## Quality of the ledger

Classes of shipped unsafe code: 1716 by machine (106 of them unknown), 3676 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 966, unsafe-extern 178, unsafe-fn 371, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1640, function type 56, unsafe-block 3487, unsafe-extern 180, unsafe-fn 1791, unsafe-impl 10; 7164 in all.

Rust files in no unit: none.

Assembly files: 68. 64 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1303 | 0 | 0 | 0 | 0 | 0 | 1303 | 813 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 45 |
| pbt | 423 | 0 | 0 | 0 | 0 | 163 | 586 | 968 |
