# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 276 | 68 | 281 |
| external-body | 334 | 17 | 9 | 351 | 343 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 86 | 0 | 0 | 86 | 86 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 38 | 0 | 0 | 38 | 38 |
| tracked-assume-new | 179 | 0 | 1 | 179 | 180 |
| unchecked-attribute | 86 | 0 | 0 | 86 | 86 |
| unsafe-block | 2949 | 197 | 311 | 3146 | 3260 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1459 | 109 | 71 | 1568 | 1530 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 5467 | 421 | 747 | 5888 | 6214 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2949 | 197 | 311 | 3146 | 3260 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1459 | 109 | 71 | 1568 | 1530 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 4595 | 317 | 390 | 4912 | 4985 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 410 | 32 | 0 | 0 | 18 | 9 | 0 | 1 | 0 | 0 | 190 | 56 | 716 |
| partly | 5 | 2 | 0 | 0 | 9 | 6 | 0 | 2 | 0 | 0 | 75 | 8 | 107 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 0 | 25 | 79 | 0 | 4 | 3 | 2 | 216 | 10 | 345 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 32 | 402 | 37 | 12 | 88 | 78 | 1987 | 1091 | 3738 |
| **all** | 429 | 37 | 1 | 1 | 85 | 497 | 37 | 19 | 91 | 80 | 2470 | 1165 | 4912 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 526 | 13 | 0 | 46 | 0 | 287 | 872 |
| other | 0 | 4 | 4 | 70 | 0 | 406 | 484 |
| boundary | 190 | 82 | 2 | 219 | 0 | 1918 | 2411 |
| unknown | 0 | 8 | 0 | 10 | 0 | 1127 | 1145 |

Provable with Verus and not proven: 346.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 358 | 32 | 0 | 0 | 18 | 9 | 0 | 1 | 0 | 0 | 190 | 55 | 663 |
| partly | 5 | 2 | 0 | 0 | 9 | 7 | 0 | 2 | 0 | 0 | 77 | 8 | 110 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 0 | 25 | 79 | 0 | 4 | 3 | 2 | 203 | 8 | 330 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 33 | 428 | 37 | 12 | 88 | 78 | 2116 | 1072 | 3876 |
| **all** | 378 | 37 | 1 | 1 | 86 | 524 | 37 | 19 | 91 | 80 | 2588 | 1143 | 4985 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 473 | 13 | 0 | 46 | 0 | 288 | 820 |
| other | 0 | 5 | 4 | 70 | 0 | 430 | 509 |
| boundary | 190 | 84 | 2 | 206 | 0 | 2050 | 2532 |
| unknown | 0 | 8 | 0 | 8 | 0 | 1108 | 1124 |

Provable with Verus and not proven: 347.

## Quality of the ledger

Classes of shipped unsafe code: 3018 by machine (1186 of them unknown), 2234 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1362, unsafe-extern 197, unsafe-fn 440, unsafe-impl 4.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3465, unsafe-extern 199, unsafe-fn 1639, unsafe-impl 7; 6929 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
