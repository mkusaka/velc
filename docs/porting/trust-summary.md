# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 3 | 64 | 278 | 67 | 281 |
| external-body | 142 | 14 | 13 | 156 | 155 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 91 | 2 | 0 | 93 | 91 |
| global-asm | 123 | 32 | 71 | 155 | 194 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 14 | 0 | 0 | 14 | 14 |
| tracked-assume-new | 26 | 0 | 0 | 26 | 26 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 3095 | 362 | 688 | 3457 | 3783 |
| unsafe-extern | 169 | 18 | 14 | 187 | 183 |
| unsafe-fn | 1309 | 201 | 161 | 1510 | 1470 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 5097 | 694 | 1225 | 5791 | 6322 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3095 | 362 | 688 | 3457 | 3783 |
| unsafe-extern | 169 | 18 | 14 | 187 | 183 |
| unsafe-fn | 1309 | 201 | 161 | 1510 | 1470 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 4582 | 581 | 863 | 5163 | 5445 |

Not in a shipped object: ghost, external-body: 3; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 0 | 9 | 0 | 0 | 0 | 6 | 4 | 0 | 1 | 0 | 0 | 0 | 550 | 570 |
| partly | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 71 | 132 | 203 |
| model only | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 4 |
| external_body trusted | 0 | 1 | 0 | 0 | 0 | 4 | 11 | 0 | 0 | 0 | 0 | 12 | 199 | 227 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 8 | 4 | 1 | 1 | 1 | 98 | 296 | 1 | 3 | 46 | 2 | 1413 | 2285 | 4159 |
| **all** | 8 | 16 | 1 | 1 | 1 | 108 | 311 | 1 | 4 | 46 | 2 | 1498 | 3166 | 5163 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 570 | 0 | 0 | 12 | 0 | 420 | 1002 |
| other | 0 | 0 | 2 | 4 | 0 | 188 | 194 |
| boundary | 0 | 71 | 2 | 12 | 0 | 1199 | 1284 |
| unknown | 0 | 132 | 0 | 199 | 0 | 2352 | 2683 |

Provable with Verus and not proven: 432.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 0 | 9 | 0 | 0 | 0 | 6 | 4 | 0 | 1 | 0 | 0 | 0 | 691 | 711 |
| partly | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 71 | 170 | 241 |
| model only | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 4 |
| external_body trusted | 0 | 1 | 0 | 0 | 0 | 4 | 11 | 0 | 0 | 0 | 0 | 13 | 199 | 228 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 4 | 1 | 1 | 1 | 98 | 315 | 1 | 4 | 66 | 2 | 1527 | 2231 | 4261 |
| **all** | 10 | 16 | 1 | 1 | 1 | 108 | 330 | 1 | 5 | 66 | 2 | 1613 | 3291 | 5445 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 711 | 0 | 0 | 12 | 0 | 442 | 1165 |
| other | 0 | 0 | 2 | 4 | 0 | 184 | 190 |
| boundary | 0 | 71 | 2 | 13 | 0 | 1317 | 1403 |
| unknown | 0 | 170 | 0 | 199 | 0 | 2318 | 2687 |

Provable with Verus and not proven: 454.

## Quality of the ledger

Classes of shipped unsafe code: 5879 by machine (3704 of them unknown), 119 by reading, 28 after an attempted proof.

No safety condition is written: unsafe-block 2076, unsafe-extern 201, unsafe-fn 596, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1570, function type 56, unsafe-block 4154, unsafe-extern 201, unsafe-fn 1672, unsafe-impl 9; 7662 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
