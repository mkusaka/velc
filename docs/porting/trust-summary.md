# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 3 | 64 | 278 | 67 | 281 |
| external-body | 155 | 14 | 13 | 169 | 168 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 94 | 2 | 0 | 96 | 94 |
| global-asm | 123 | 32 | 71 | 155 | 194 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 15 | 0 | 0 | 15 | 15 |
| tracked-assume-new | 29 | 0 | 0 | 29 | 29 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 3140 | 362 | 688 | 3502 | 3828 |
| unsafe-extern | 170 | 18 | 14 | 188 | 184 |
| unsafe-fn | 1334 | 201 | 161 | 1535 | 1495 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 5188 | 694 | 1225 | 5882 | 6413 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3140 | 362 | 688 | 3502 | 3828 |
| unsafe-extern | 170 | 18 | 14 | 188 | 184 |
| unsafe-fn | 1334 | 201 | 161 | 1535 | 1495 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 4653 | 581 | 863 | 5234 | 5516 |

Not in a shipped object: ghost, external-body: 3; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 0 | 32 | 0 | 0 | 0 | 6 | 4 | 0 | 1 | 0 | 0 | 0 | 550 | 593 |
| partly | 0 | 1 | 0 | 0 | 0 | 5 | 0 | 0 | 0 | 0 | 0 | 75 | 132 | 213 |
| model only | 0 | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 0 | 1 | 0 | 0 | 0 | 4 | 20 | 0 | 0 | 0 | 0 | 23 | 199 | 247 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 8 | 4 | 1 | 1 | 1 | 98 | 321 | 3 | 3 | 46 | 2 | 1427 | 2261 | 4176 |
| **all** | 8 | 41 | 1 | 1 | 1 | 113 | 345 | 3 | 4 | 46 | 2 | 1527 | 3142 | 5234 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 593 | 1 | 0 | 12 | 0 | 420 | 1026 |
| other | 0 | 0 | 3 | 13 | 0 | 214 | 230 |
| boundary | 0 | 80 | 2 | 23 | 0 | 1214 | 1319 |
| unknown | 0 | 132 | 0 | 199 | 0 | 2328 | 2659 |

Provable with Verus and not proven: 433.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 0 | 32 | 0 | 0 | 0 | 6 | 4 | 0 | 1 | 0 | 0 | 0 | 691 | 734 |
| partly | 0 | 1 | 0 | 0 | 0 | 5 | 0 | 0 | 0 | 0 | 0 | 75 | 170 | 251 |
| model only | 0 | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 0 | 1 | 0 | 0 | 0 | 4 | 20 | 0 | 0 | 0 | 0 | 24 | 199 | 248 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 4 | 1 | 1 | 1 | 98 | 340 | 3 | 4 | 66 | 2 | 1541 | 2207 | 4278 |
| **all** | 10 | 41 | 1 | 1 | 1 | 113 | 364 | 3 | 5 | 66 | 2 | 1642 | 3267 | 5516 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 734 | 1 | 0 | 12 | 0 | 442 | 1189 |
| other | 0 | 0 | 3 | 13 | 0 | 210 | 226 |
| boundary | 0 | 80 | 2 | 24 | 0 | 1332 | 1438 |
| unknown | 0 | 170 | 0 | 199 | 0 | 2294 | 2663 |

Provable with Verus and not proven: 455.

## Quality of the ledger

Classes of shipped unsafe code: 5856 by machine (3680 of them unknown), 189 by reading, 52 after an attempted proof.

No safety condition is written: unsafe-block 2048, unsafe-extern 202, unsafe-fn 593, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1570, function type 58, unsafe-block 4199, unsafe-extern 202, unsafe-fn 1697, unsafe-impl 9; 7735 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
