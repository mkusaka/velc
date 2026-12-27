# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 276 | 68 | 281 |
| external-body | 354 | 16 | 11 | 370 | 365 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 87 | 0 | 0 | 87 | 87 |
| global-asm | 141 | 23 | 71 | 164 | 212 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 36 | 0 | 0 | 36 | 36 |
| tracked-assume-new | 157 | 0 | 1 | 157 | 158 |
| unchecked-attribute | 88 | 0 | 0 | 88 | 88 |
| unsafe-block | 2996 | 195 | 315 | 3191 | 3311 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1472 | 105 | 71 | 1577 | 1543 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 5524 | 414 | 753 | 5938 | 6277 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2996 | 195 | 315 | 3191 | 3311 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1472 | 105 | 71 | 1577 | 1543 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 4655 | 311 | 394 | 4966 | 5049 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 318 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 17 | 223 | 614 |
| partly | 0 | 2 | 0 | 0 | 9 | 0 | 0 | 2 | 0 | 0 | 185 | 46 | 244 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 0 | 18 | 79 | 0 | 4 | 2 | 2 | 208 | 71 | 390 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 27 | 383 | 37 | 12 | 72 | 76 | 1929 | 1165 | 3712 |
| **all** | 332 | 37 | 1 | 1 | 73 | 468 | 37 | 19 | 74 | 78 | 2341 | 1505 | 4966 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 597 | 6 | 0 | 45 | 0 | 274 | 922 |
| other | 0 | 0 | 4 | 70 | 0 | 377 | 451 |
| boundary | 17 | 192 | 2 | 204 | 0 | 1858 | 2273 |
| unknown | 0 | 46 | 0 | 71 | 0 | 1203 | 1320 |

Provable with Verus and not proven: 325.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 266 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 17 | 223 | 562 |
| partly | 0 | 2 | 0 | 0 | 9 | 0 | 0 | 2 | 0 | 0 | 198 | 46 | 257 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 0 | 18 | 79 | 0 | 4 | 2 | 2 | 194 | 71 | 376 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 28 | 400 | 37 | 12 | 73 | 76 | 2064 | 1146 | 3848 |
| **all** | 281 | 37 | 1 | 1 | 74 | 485 | 37 | 19 | 75 | 78 | 2475 | 1486 | 5049 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 545 | 6 | 0 | 45 | 0 | 275 | 871 |
| other | 0 | 0 | 4 | 70 | 0 | 392 | 466 |
| boundary | 17 | 205 | 2 | 190 | 0 | 1996 | 2410 |
| unknown | 0 | 46 | 0 | 71 | 0 | 1185 | 1302 |

Provable with Verus and not proven: 326.

## Quality of the ledger

Classes of shipped unsafe code: 3395 by machine (1527 of them unknown), 1919 by reading, 46 after an attempted proof.

No safety condition is written: unsafe-block 1383, unsafe-extern 197, unsafe-fn 447, unsafe-impl 4.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3514, unsafe-extern 199, unsafe-fn 1648, unsafe-impl 7; 6987 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
