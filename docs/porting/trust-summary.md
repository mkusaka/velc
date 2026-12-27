# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 276 | 68 | 281 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 338 | 17 | 9 | 355 | 347 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 87 | 0 | 0 | 87 | 87 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 38 | 0 | 0 | 38 | 38 |
| tracked-assume-new | 179 | 0 | 1 | 179 | 180 |
| unchecked-attribute | 89 | 0 | 0 | 89 | 89 |
| unsafe-block | 2930 | 197 | 311 | 3127 | 3241 |
| unsafe-extern | 179 | 11 | 8 | 190 | 187 |
| unsafe-fn | 1459 | 109 | 71 | 1568 | 1530 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 5457 | 421 | 747 | 5878 | 6204 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2930 | 197 | 311 | 3127 | 3241 |
| unsafe-extern | 179 | 11 | 8 | 190 | 187 |
| unsafe-fn | 1459 | 109 | 71 | 1568 | 1530 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 4575 | 317 | 390 | 4892 | 4965 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 410 | 32 | 0 | 0 | 18 | 10 | 0 | 1 | 0 | 0 | 191 | 56 | 718 |
| partly | 5 | 2 | 0 | 0 | 9 | 8 | 0 | 2 | 0 | 0 | 75 | 8 | 109 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 0 | 25 | 81 | 0 | 4 | 3 | 2 | 217 | 10 | 348 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 32 | 382 | 37 | 12 | 88 | 78 | 1984 | 1087 | 3711 |
| **all** | 429 | 37 | 1 | 1 | 85 | 482 | 37 | 19 | 91 | 80 | 2469 | 1161 | 4892 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 527 | 15 | 0 | 46 | 0 | 267 | 855 |
| other | 0 | 4 | 4 | 72 | 0 | 405 | 485 |
| boundary | 191 | 82 | 2 | 220 | 0 | 1916 | 2411 |
| unknown | 0 | 8 | 0 | 10 | 0 | 1123 | 1141 |

Provable with Verus and not proven: 328.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 358 | 32 | 0 | 0 | 18 | 10 | 0 | 1 | 0 | 0 | 191 | 55 | 665 |
| partly | 5 | 2 | 0 | 0 | 9 | 9 | 0 | 2 | 0 | 0 | 77 | 8 | 112 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 0 | 25 | 81 | 0 | 4 | 3 | 2 | 204 | 8 | 333 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 33 | 408 | 37 | 12 | 88 | 78 | 2113 | 1068 | 3849 |
| **all** | 378 | 37 | 1 | 1 | 86 | 509 | 37 | 19 | 91 | 80 | 2587 | 1139 | 4965 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 474 | 15 | 0 | 46 | 0 | 268 | 803 |
| other | 0 | 5 | 4 | 72 | 0 | 429 | 510 |
| boundary | 191 | 84 | 2 | 207 | 0 | 2048 | 2532 |
| unknown | 0 | 8 | 0 | 8 | 0 | 1104 | 1120 |

Provable with Verus and not proven: 329.

## Quality of the ledger

Classes of shipped unsafe code: 2992 by machine (1182 of them unknown), 2240 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1342, unsafe-extern 196, unsafe-fn 438, unsafe-impl 4.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 56, unsafe-block 3446, unsafe-extern 198, unsafe-fn 1639, unsafe-impl 7; 6910 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| pbt | 284 | 0 | 0 | 0 | 0 | 81 | 365 | 674 |
