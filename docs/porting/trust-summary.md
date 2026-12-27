# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 276 | 68 | 281 |
| external-body | 349 | 16 | 11 | 365 | 360 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 87 | 0 | 0 | 87 | 87 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 37 | 0 | 0 | 37 | 37 |
| tracked-assume-new | 163 | 0 | 1 | 163 | 164 |
| unchecked-attribute | 86 | 0 | 0 | 86 | 86 |
| unsafe-block | 2999 | 195 | 315 | 3194 | 3314 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1470 | 105 | 71 | 1575 | 1541 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 5527 | 414 | 753 | 5941 | 6280 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2999 | 195 | 315 | 3194 | 3314 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1470 | 105 | 71 | 1575 | 1541 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 4656 | 311 | 394 | 4967 | 5050 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 318 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 13 | 223 | 610 |
| partly | 0 | 2 | 0 | 0 | 9 | 0 | 0 | 2 | 0 | 0 | 182 | 43 | 238 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 0 | 18 | 78 | 0 | 4 | 2 | 2 | 211 | 66 | 387 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 27 | 384 | 37 | 12 | 88 | 76 | 1933 | 1158 | 3726 |
| **all** | 332 | 37 | 1 | 1 | 73 | 468 | 37 | 19 | 90 | 78 | 2341 | 1490 | 4967 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 597 | 6 | 0 | 44 | 0 | 274 | 921 |
| other | 0 | 0 | 4 | 70 | 0 | 394 | 468 |
| boundary | 13 | 189 | 2 | 207 | 0 | 1862 | 2273 |
| unknown | 0 | 43 | 0 | 66 | 0 | 1196 | 1305 |

Provable with Verus and not proven: 324.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 266 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 13 | 223 | 558 |
| partly | 0 | 2 | 0 | 0 | 9 | 0 | 0 | 2 | 0 | 0 | 195 | 43 | 251 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 0 | 18 | 78 | 0 | 4 | 2 | 2 | 197 | 66 | 373 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 28 | 401 | 37 | 12 | 89 | 76 | 2068 | 1139 | 3862 |
| **all** | 281 | 37 | 1 | 1 | 74 | 485 | 37 | 19 | 91 | 78 | 2475 | 1471 | 5050 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 545 | 6 | 0 | 44 | 0 | 275 | 870 |
| other | 0 | 0 | 4 | 70 | 0 | 409 | 483 |
| boundary | 13 | 202 | 2 | 193 | 0 | 2000 | 2410 |
| unknown | 0 | 43 | 0 | 66 | 0 | 1178 | 1287 |

Provable with Verus and not proven: 325.

## Quality of the ledger

Classes of shipped unsafe code: 3380 by machine (1512 of them unknown), 1935 by reading, 46 after an attempted proof.

No safety condition is written: unsafe-block 1379, unsafe-extern 197, unsafe-fn 447, unsafe-impl 4.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3517, unsafe-extern 199, unsafe-fn 1646, unsafe-impl 7; 6988 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
