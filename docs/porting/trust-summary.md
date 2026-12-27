# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 276 | 68 | 281 |
| external-body | 346 | 17 | 9 | 363 | 355 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 89 | 0 | 0 | 89 | 89 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 38 | 0 | 0 | 38 | 38 |
| tracked-assume-new | 176 | 0 | 1 | 176 | 177 |
| unchecked-attribute | 86 | 0 | 0 | 86 | 86 |
| unsafe-block | 3008 | 197 | 311 | 3205 | 3319 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1477 | 109 | 71 | 1586 | 1548 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 5556 | 421 | 747 | 5977 | 6303 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3008 | 197 | 311 | 3205 | 3319 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1477 | 109 | 71 | 1586 | 1548 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 4672 | 317 | 390 | 4989 | 5062 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 318 | 32 | 0 | 0 | 18 | 9 | 0 | 1 | 0 | 0 | 33 | 228 | 639 |
| partly | 0 | 2 | 0 | 0 | 9 | 4 | 0 | 2 | 0 | 0 | 165 | 42 | 224 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 1 | 0 | 0 | 18 | 77 | 0 | 4 | 3 | 2 | 201 | 69 | 379 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 27 | 388 | 37 | 12 | 88 | 78 | 1943 | 1157 | 3741 |
| **all** | 331 | 37 | 1 | 1 | 73 | 479 | 37 | 19 | 91 | 80 | 2344 | 1496 | 4989 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 606 | 6 | 0 | 43 | 0 | 274 | 929 |
| other | 0 | 4 | 4 | 70 | 0 | 398 | 476 |
| boundary | 33 | 172 | 2 | 197 | 0 | 1874 | 2278 |
| unknown | 0 | 42 | 0 | 69 | 0 | 1195 | 1306 |

Provable with Verus and not proven: 323.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 266 | 32 | 0 | 0 | 18 | 9 | 0 | 1 | 0 | 0 | 34 | 227 | 587 |
| partly | 0 | 2 | 0 | 0 | 9 | 5 | 0 | 2 | 0 | 0 | 166 | 42 | 226 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 1 | 0 | 0 | 18 | 77 | 0 | 4 | 3 | 2 | 188 | 67 | 364 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 28 | 414 | 37 | 12 | 88 | 78 | 2072 | 1138 | 3879 |
| **all** | 280 | 37 | 1 | 1 | 74 | 506 | 37 | 19 | 91 | 80 | 2462 | 1474 | 5062 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 553 | 6 | 0 | 43 | 0 | 275 | 877 |
| other | 0 | 5 | 4 | 70 | 0 | 422 | 501 |
| boundary | 34 | 173 | 2 | 184 | 0 | 2006 | 2399 |
| unknown | 0 | 42 | 0 | 67 | 0 | 1176 | 1285 |

Provable with Verus and not proven: 324.

## Quality of the ledger

Classes of shipped unsafe code: 3382 by machine (1517 of them unknown), 1947 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1380, unsafe-extern 197, unsafe-fn 449, unsafe-impl 4.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3524, unsafe-extern 199, unsafe-fn 1657, unsafe-impl 7; 7006 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
