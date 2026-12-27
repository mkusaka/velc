# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 276 | 68 | 281 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 349 | 17 | 9 | 366 | 358 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 87 | 0 | 0 | 87 | 87 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 38 | 0 | 0 | 38 | 38 |
| tracked-assume-new | 179 | 0 | 1 | 179 | 180 |
| unchecked-attribute | 93 | 0 | 0 | 93 | 93 |
| unsafe-block | 2917 | 197 | 311 | 3114 | 3228 |
| unsafe-extern | 178 | 11 | 8 | 189 | 186 |
| unsafe-fn | 1461 | 109 | 71 | 1570 | 1532 |
| unsafe-impl | 11 | 0 | 0 | 11 | 11 |
| **all** | 5464 | 421 | 747 | 5885 | 6211 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2917 | 197 | 311 | 3114 | 3228 |
| unsafe-extern | 178 | 11 | 8 | 189 | 186 |
| unsafe-fn | 1461 | 109 | 71 | 1570 | 1532 |
| unsafe-impl | 11 | 0 | 0 | 11 | 11 |
| **all** | 4567 | 317 | 390 | 4884 | 4957 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 410 | 32 | 0 | 18 | 10 | 0 | 1 | 0 | 0 | 195 | 56 | 722 |
| partly | 5 | 2 | 0 | 9 | 8 | 0 | 2 | 0 | 0 | 75 | 8 | 109 |
| model only | 0 | 2 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 25 | 81 | 0 | 4 | 8 | 2 | 217 | 10 | 353 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 33 | 380 | 37 | 12 | 86 | 76 | 1982 | 1078 | 3694 |
| **all** | 429 | 37 | 1 | 86 | 480 | 37 | 19 | 94 | 78 | 2471 | 1152 | 4884 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 527 | 15 | 0 | 46 | 0 | 266 | 854 |
| other | 0 | 4 | 4 | 77 | 0 | 412 | 497 |
| boundary | 195 | 82 | 2 | 220 | 0 | 1912 | 2411 |
| unknown | 0 | 8 | 0 | 10 | 0 | 1104 | 1122 |

Provable with Verus and not proven: 327.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 358 | 32 | 0 | 18 | 10 | 0 | 1 | 0 | 0 | 195 | 55 | 669 |
| partly | 5 | 2 | 0 | 9 | 9 | 0 | 2 | 0 | 0 | 77 | 8 | 112 |
| model only | 0 | 2 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 25 | 81 | 0 | 4 | 8 | 2 | 204 | 8 | 338 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 34 | 406 | 37 | 12 | 86 | 76 | 2111 | 1059 | 3832 |
| **all** | 378 | 37 | 1 | 87 | 507 | 37 | 19 | 94 | 78 | 2589 | 1130 | 4957 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 474 | 15 | 0 | 46 | 0 | 267 | 802 |
| other | 0 | 5 | 4 | 77 | 0 | 436 | 522 |
| boundary | 195 | 84 | 2 | 207 | 0 | 2044 | 2532 |
| unknown | 0 | 8 | 0 | 8 | 0 | 1085 | 1101 |

Provable with Verus and not proven: 328.

## Quality of the ledger

Classes of shipped unsafe code: 2970 by machine (1173 of them unknown), 2254 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1320, unsafe-extern 195, unsafe-fn 438, unsafe-impl 4.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 56, unsafe-block 3433, unsafe-extern 197, unsafe-fn 1641, unsafe-impl 11; 6902 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| pbt | 284 | 0 | 0 | 0 | 0 | 81 | 365 | 674 |
