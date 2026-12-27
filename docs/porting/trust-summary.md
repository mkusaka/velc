# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 276 | 68 | 281 |
| external-body | 347 | 16 | 11 | 363 | 358 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 89 | 0 | 0 | 89 | 89 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 38 | 0 | 0 | 38 | 38 |
| tracked-assume-new | 177 | 0 | 1 | 177 | 178 |
| unchecked-attribute | 86 | 0 | 0 | 86 | 86 |
| unsafe-block | 3006 | 195 | 315 | 3201 | 3321 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1475 | 105 | 71 | 1580 | 1546 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 5554 | 414 | 753 | 5968 | 6307 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3006 | 195 | 315 | 3201 | 3321 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1475 | 105 | 71 | 1580 | 1546 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 4668 | 311 | 394 | 4979 | 5062 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 318 | 32 | 0 | 0 | 18 | 9 | 0 | 1 | 0 | 0 | 13 | 228 | 619 |
| partly | 0 | 2 | 0 | 0 | 9 | 2 | 0 | 2 | 0 | 0 | 182 | 42 | 239 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 1 | 0 | 0 | 18 | 77 | 0 | 4 | 3 | 2 | 204 | 69 | 382 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 27 | 384 | 37 | 12 | 88 | 78 | 1937 | 1159 | 3733 |
| **all** | 331 | 37 | 1 | 1 | 73 | 473 | 37 | 19 | 91 | 80 | 2338 | 1498 | 4979 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 606 | 6 | 0 | 44 | 0 | 274 | 930 |
| other | 0 | 2 | 4 | 69 | 0 | 394 | 469 |
| boundary | 13 | 189 | 2 | 200 | 0 | 1868 | 2272 |
| unknown | 0 | 42 | 0 | 69 | 0 | 1197 | 1308 |

Provable with Verus and not proven: 323.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 266 | 32 | 0 | 0 | 18 | 9 | 0 | 1 | 0 | 0 | 13 | 228 | 567 |
| partly | 0 | 2 | 0 | 0 | 9 | 2 | 0 | 2 | 0 | 0 | 195 | 42 | 252 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 1 | 0 | 0 | 18 | 77 | 0 | 4 | 3 | 2 | 192 | 67 | 368 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 28 | 401 | 37 | 12 | 89 | 78 | 2072 | 1140 | 3869 |
| **all** | 280 | 37 | 1 | 1 | 74 | 490 | 37 | 19 | 92 | 80 | 2474 | 1477 | 5062 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 554 | 6 | 0 | 44 | 0 | 275 | 879 |
| other | 0 | 2 | 4 | 69 | 0 | 409 | 484 |
| boundary | 13 | 202 | 2 | 188 | 0 | 2006 | 2411 |
| unknown | 0 | 42 | 0 | 67 | 0 | 1179 | 1288 |

Provable with Verus and not proven: 324.

## Quality of the ledger

Classes of shipped unsafe code: 3386 by machine (1520 of them unknown), 1937 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1379, unsafe-extern 197, unsafe-fn 446, unsafe-impl 4.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3524, unsafe-extern 199, unsafe-fn 1651, unsafe-impl 7; 7000 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
