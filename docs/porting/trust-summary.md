# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 3 | 64 | 278 | 67 | 281 |
| external-body | 142 | 40 | 13 | 182 | 155 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 91 | 7 | 0 | 98 | 91 |
| global-asm | 123 | 32 | 71 | 155 | 194 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 14 | 1 | 0 | 15 | 14 |
| tracked-assume-new | 26 | 12 | 0 | 38 | 26 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 3095 | 379 | 688 | 3474 | 3783 |
| unsafe-extern | 169 | 19 | 14 | 188 | 183 |
| unsafe-fn | 1309 | 219 | 161 | 1528 | 1470 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 5097 | 774 | 1225 | 5871 | 6322 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3095 | 379 | 688 | 3474 | 3783 |
| unsafe-extern | 169 | 19 | 14 | 188 | 183 |
| unsafe-fn | 1309 | 219 | 161 | 1528 | 1470 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 4582 | 617 | 863 | 5199 | 5445 |

Not in a shipped object: ghost, external-body: 3; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 0 | 9 | 0 | 0 | 0 | 6 | 4 | 0 | 1 | 0 | 0 | 0 | 559 | 579 |
| partly | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 95 | 132 | 227 |
| model only | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 4 |
| external_body trusted | 0 | 3 | 0 | 0 | 0 | 20 | 15 | 0 | 0 | 0 | 0 | 22 | 199 | 259 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 4 | 1 | 1 | 1 | 102 | 376 | 1 | 5 | 58 | 2 | 1453 | 2116 | 4130 |
| **all** | 10 | 18 | 1 | 1 | 1 | 128 | 395 | 1 | 6 | 58 | 2 | 1572 | 3006 | 5199 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 579 | 0 | 0 | 31 | 0 | 520 | 1130 |
| other | 0 | 0 | 2 | 7 | 0 | 194 | 203 |
| boundary | 0 | 95 | 2 | 22 | 0 | 1238 | 1357 |
| unknown | 0 | 132 | 0 | 199 | 0 | 2178 | 2509 |

Provable with Verus and not proven: 551.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 0 | 9 | 0 | 0 | 0 | 6 | 4 | 0 | 1 | 0 | 0 | 0 | 691 | 711 |
| partly | 0 | 0 | 0 | 0 | 0 | 0 | 31 | 0 | 0 | 0 | 0 | 78 | 132 | 241 |
| model only | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 4 |
| external_body trusted | 0 | 1 | 0 | 0 | 0 | 25 | 11 | 0 | 0 | 0 | 0 | 18 | 173 | 228 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 14 | 12 | 1 | 1 | 1 | 105 | 480 | 1 | 6 | 69 | 2 | 1541 | 2028 | 4261 |
| **all** | 14 | 24 | 1 | 1 | 1 | 136 | 526 | 1 | 7 | 69 | 2 | 1639 | 3024 | 5445 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 711 | 31 | 0 | 33 | 0 | 650 | 1425 |
| other | 0 | 0 | 2 | 4 | 0 | 193 | 199 |
| boundary | 0 | 78 | 2 | 18 | 0 | 1333 | 1431 |
| unknown | 0 | 132 | 0 | 173 | 0 | 2085 | 2390 |

Provable with Verus and not proven: 714.

## Quality of the ledger

Classes of shipped unsafe code: 5417 by machine (3277 of them unknown), 617 by reading, 28 after an attempted proof.

No safety condition is written: unsafe-block 2050, unsafe-extern 202, unsafe-fn 578, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1570, function type 56, unsafe-block 4171, unsafe-extern 202, unsafe-fn 1690, unsafe-impl 9; 7698 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
