# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 277 | 68 | 282 |
| external-body | 305 | 12 | 10 | 317 | 315 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 86 | 0 | 0 | 86 | 86 |
| global-asm | 141 | 23 | 71 | 164 | 212 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 25 | 0 | 0 | 25 | 25 |
| tracked-assume-new | 154 | 0 | 1 | 154 | 155 |
| unchecked-attribute | 88 | 0 | 0 | 88 | 88 |
| unsafe-block | 3035 | 211 | 315 | 3246 | 3350 |
| unsafe-extern | 178 | 11 | 8 | 189 | 186 |
| unsafe-fn | 1472 | 108 | 70 | 1580 | 1542 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5500 | 429 | 752 | 5929 | 6252 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3035 | 211 | 315 | 3246 | 3350 |
| unsafe-extern | 178 | 11 | 8 | 189 | 186 |
| unsafe-fn | 1472 | 108 | 70 | 1580 | 1542 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4695 | 330 | 393 | 5025 | 5088 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 318 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 17 | 198 | 589 |
| partly | 0 | 2 | 0 | 0 | 9 | 0 | 0 | 2 | 0 | 0 | 164 | 46 | 223 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 1 | 0 | 0 | 18 | 60 | 0 | 4 | 2 | 2 | 184 | 73 | 348 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 8 | 0 | 1 | 1 | 37 | 379 | 37 | 12 | 73 | 74 | 1811 | 1426 | 3859 |
| **all** | 330 | 37 | 1 | 1 | 83 | 445 | 37 | 19 | 75 | 76 | 2178 | 1743 | 5025 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 572 | 6 | 0 | 45 | 0 | 315 | 938 |
| other | 0 | 0 | 4 | 50 | 0 | 338 | 392 |
| boundary | 17 | 171 | 2 | 180 | 0 | 1739 | 2109 |
| unknown | 0 | 46 | 0 | 73 | 0 | 1467 | 1586 |

Provable with Verus and not proven: 366.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 266 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 17 | 199 | 538 |
| partly | 0 | 2 | 0 | 0 | 9 | 0 | 0 | 2 | 0 | 0 | 178 | 46 | 237 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 1 | 0 | 0 | 18 | 60 | 0 | 4 | 2 | 2 | 171 | 73 | 335 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 38 | 395 | 37 | 13 | 74 | 74 | 1926 | 1403 | 3972 |
| **all** | 280 | 37 | 1 | 1 | 84 | 461 | 37 | 20 | 76 | 76 | 2294 | 1721 | 5088 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 521 | 6 | 0 | 45 | 0 | 324 | 896 |
| other | 0 | 0 | 4 | 50 | 0 | 346 | 400 |
| boundary | 17 | 185 | 2 | 167 | 0 | 1857 | 2228 |
| unknown | 0 | 46 | 0 | 73 | 0 | 1445 | 1564 |

Provable with Verus and not proven: 375.

## Quality of the ledger

Classes of shipped unsafe code: 3759 by machine (1801 of them unknown), 1613 by reading, 46 after an attempted proof.

No safety condition is written: unsafe-block 1478, unsafe-extern 195, unsafe-fn 470, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3569, unsafe-extern 197, unsafe-fn 1650, unsafe-impl 10; 7045 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
