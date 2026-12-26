# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 2 | 64 | 278 | 66 | 280 |
| external-body | 143 | 14 | 13 | 157 | 156 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 91 | 2 | 0 | 93 | 91 |
| global-asm | 123 | 32 | 71 | 155 | 194 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 13 | 0 | 0 | 13 | 13 |
| tracked-assume-new | 34 | 0 | 0 | 34 | 34 |
| unchecked-attribute | 108 | 0 | 0 | 108 | 108 |
| unsafe-block | 3089 | 362 | 688 | 3451 | 3777 |
| unsafe-extern | 169 | 18 | 14 | 187 | 183 |
| unsafe-fn | 1304 | 201 | 161 | 1505 | 1465 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 5086 | 694 | 1225 | 5780 | 6311 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3089 | 362 | 688 | 3451 | 3777 |
| unsafe-extern | 169 | 18 | 14 | 187 | 183 |
| unsafe-fn | 1304 | 201 | 161 | 1505 | 1465 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 4571 | 581 | 863 | 5152 | 5434 |

Not in a shipped object: ghost, external-body: 2; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 0 | 9 | 0 | 0 | 0 | 6 | 4 | 0 | 1 | 0 | 0 | 0 | 550 | 570 |
| partly | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 65 | 120 | 185 |
| model only | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 4 |
| external_body trusted | 0 | 1 | 0 | 0 | 0 | 4 | 11 | 0 | 0 | 0 | 0 | 12 | 189 | 217 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 8 | 4 | 1 | 1 | 1 | 97 | 296 | 1 | 3 | 46 | 2 | 1425 | 2291 | 4176 |
| **all** | 8 | 16 | 1 | 1 | 1 | 107 | 311 | 1 | 4 | 46 | 2 | 1504 | 3150 | 5152 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 570 | 0 | 0 | 12 | 0 | 419 | 1001 |
| other | 0 | 0 | 2 | 4 | 0 | 188 | 194 |
| boundary | 0 | 65 | 2 | 12 | 0 | 1211 | 1290 |
| unknown | 0 | 120 | 0 | 189 | 0 | 2358 | 2667 |

Provable with Verus and not proven: 431.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 0 | 9 | 0 | 0 | 0 | 6 | 4 | 0 | 1 | 0 | 0 | 0 | 691 | 711 |
| partly | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 65 | 158 | 223 |
| model only | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 4 |
| external_body trusted | 0 | 1 | 0 | 0 | 0 | 4 | 11 | 0 | 0 | 0 | 0 | 13 | 189 | 218 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 4 | 1 | 1 | 1 | 97 | 315 | 1 | 4 | 66 | 2 | 1539 | 2237 | 4278 |
| **all** | 10 | 16 | 1 | 1 | 1 | 107 | 330 | 1 | 5 | 66 | 2 | 1619 | 3275 | 5434 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 711 | 0 | 0 | 12 | 0 | 441 | 1164 |
| other | 0 | 0 | 2 | 4 | 0 | 184 | 190 |
| boundary | 0 | 65 | 2 | 13 | 0 | 1329 | 1409 |
| unknown | 0 | 158 | 0 | 189 | 0 | 2324 | 2671 |

Provable with Verus and not proven: 453.

## Quality of the ledger

Classes of shipped unsafe code: 5869 by machine (3688 of them unknown), 118 by reading, 28 after an attempted proof.

No safety condition is written: unsafe-block 2088, unsafe-extern 201, unsafe-fn 595, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1570, function type 57, unsafe-block 4148, unsafe-extern 201, unsafe-fn 1667, unsafe-impl 9; 7652 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
