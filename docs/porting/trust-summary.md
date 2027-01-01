# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 69 | 285 | 74 | 290 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 530 | 30 | 19 | 560 | 549 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 52 | 0 | 0 | 52 | 52 |
| global-asm | 137 | 23 | 72 | 160 | 209 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 45 | 0 | 0 | 45 | 45 |
| tracked-assume-new | 166 | 0 | 1 | 166 | 167 |
| unchecked-attribute | 359 | 18 | 12 | 377 | 371 |
| unsafe-block | 2959 | 189 | 312 | 3148 | 3271 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1608 | 100 | 72 | 1708 | 1680 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 6037 | 441 | 779 | 6478 | 6816 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2959 | 189 | 312 | 3148 | 3271 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1608 | 100 | 72 | 1708 | 1680 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4739 | 300 | 390 | 5039 | 5129 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; ghost, no-decreases: 1; ghost, unchecked-attribute: 1; ghost, unsafe-block: 2; ghost, unsafe-fn: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 457 | 33 | 0 | 1 | 26 | 55 | 0 | 0 | 27 | 2 | 2 | 6 | 504 | 19 | 1132 |
| partly | 5 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 11 | 4 | 0 | 162 | 8 | 203 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 2 | 29 | 85 | 0 | 0 | 9 | 13 | 2 | 5 | 326 | 0 | 478 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 0 | 16 | 490 | 38 | 2 | 36 | 197 | 132 | 2 | 2234 | 72 | 3221 |
| **all** | 469 | 37 | 1 | 3 | 74 | 638 | 38 | 2 | 74 | 223 | 140 | 13 | 3228 | 99 | 5039 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 604 | 11 | 0 | 48 | 0 | 132 | 795 |
| other | 4 | 13 | 3 | 83 | 0 | 734 | 837 |
| boundary | 524 | 171 | 2 | 347 | 0 | 2277 | 3321 |
| unknown | 0 | 8 | 0 | 0 | 0 | 78 | 86 |

Provable with Verus and not proven: 191.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 431 | 33 | 0 | 1 | 26 | 55 | 0 | 0 | 27 | 2 | 2 | 6 | 509 | 20 | 1112 |
| partly | 5 | 1 | 0 | 0 | 2 | 9 | 0 | 0 | 2 | 11 | 4 | 0 | 161 | 8 | 203 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 2 | 29 | 85 | 0 | 0 | 9 | 13 | 2 | 5 | 323 | 1 | 476 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 0 | 22 | 499 | 38 | 2 | 36 | 197 | 132 | 2 | 2332 | 72 | 3333 |
| **all** | 442 | 37 | 1 | 3 | 80 | 648 | 38 | 2 | 74 | 223 | 140 | 13 | 3327 | 101 | 5129 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 578 | 11 | 0 | 48 | 0 | 120 | 757 |
| other | 4 | 14 | 3 | 83 | 0 | 750 | 854 |
| boundary | 530 | 170 | 2 | 344 | 0 | 2385 | 3431 |
| unknown | 0 | 8 | 0 | 1 | 0 | 78 | 87 |

Provable with Verus and not proven: 179.

## Quality of the ledger

Classes of shipped unsafe code: 1711 by machine (103 of them unknown), 3668 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 962, unsafe-extern 177, unsafe-fn 372, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1640, function type 56, unsafe-block 3470, unsafe-extern 179, unsafe-fn 1781, unsafe-impl 10; 7136 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1303 | 0 | 0 | 0 | 0 | 0 | 1303 | 813 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 45 |
| pbt | 419 | 0 | 0 | 0 | 0 | 163 | 582 | 955 |
