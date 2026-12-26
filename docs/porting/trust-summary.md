# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 3 | 64 | 278 | 67 | 281 |
| external-body | 216 | 45 | 13 | 261 | 229 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 94 | 7 | 0 | 101 | 94 |
| global-asm | 123 | 32 | 71 | 155 | 194 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 21 | 1 | 0 | 22 | 21 |
| tracked-assume-new | 41 | 14 | 0 | 55 | 41 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 3108 | 398 | 688 | 3506 | 3796 |
| unsafe-extern | 170 | 19 | 14 | 189 | 184 |
| unsafe-fn | 1351 | 229 | 161 | 1580 | 1512 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 5252 | 810 | 1225 | 6062 | 6477 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3108 | 398 | 688 | 3506 | 3796 |
| unsafe-extern | 170 | 19 | 14 | 189 | 184 |
| unsafe-fn | 1351 | 229 | 161 | 1580 | 1512 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 4638 | 646 | 863 | 5284 | 5501 |

Not in a shipped object: ghost, external-body: 3; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 2 | 34 | 0 | 0 | 0 | 0 | 5 | 0 | 1 | 0 | 0 | 12 | 557 | 611 |
| partly | 0 | 1 | 0 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 163 | 131 | 303 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 2 | 6 | 0 | 0 | 0 | 24 | 38 | 0 | 0 | 2 | 0 | 77 | 178 | 327 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 1 | 75 | 374 | 3 | 2 | 58 | 2 | 1462 | 2047 | 4036 |
| **all** | 14 | 44 | 1 | 1 | 1 | 106 | 418 | 3 | 5 | 60 | 2 | 1716 | 2913 | 5284 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 599 | 2 | 0 | 59 | 0 | 380 | 1040 |
| other | 0 | 0 | 5 | 23 | 0 | 295 | 323 |
| boundary | 12 | 170 | 2 | 67 | 0 | 1254 | 1505 |
| unknown | 0 | 131 | 0 | 178 | 0 | 2107 | 2416 |

Provable with Verus and not proven: 441.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 2 | 34 | 0 | 0 | 0 | 0 | 5 | 0 | 1 | 0 | 0 | 12 | 679 | 733 |
| partly | 0 | 1 | 0 | 0 | 0 | 6 | 31 | 0 | 2 | 0 | 0 | 135 | 131 | 306 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 2 | 4 | 0 | 0 | 0 | 23 | 34 | 0 | 0 | 2 | 0 | 71 | 152 | 288 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 14 | 8 | 1 | 1 | 1 | 78 | 478 | 3 | 3 | 69 | 2 | 1550 | 1959 | 4167 |
| **all** | 18 | 50 | 1 | 1 | 1 | 108 | 549 | 3 | 6 | 71 | 2 | 1770 | 2921 | 5501 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 721 | 33 | 0 | 55 | 0 | 437 | 1246 |
| other | 0 | 0 | 5 | 20 | 0 | 367 | 392 |
| boundary | 12 | 142 | 2 | 61 | 0 | 1349 | 1566 |
| unknown | 0 | 131 | 0 | 152 | 0 | 2014 | 2297 |

Provable with Verus and not proven: 525.

## Quality of the ledger

Classes of shipped unsafe code: 5312 by machine (3184 of them unknown), 784 by reading, 51 after an attempted proof.

No safety condition is written: unsafe-block 1980, unsafe-extern 201, unsafe-fn 569, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1572, function type 58, unsafe-block 4203, unsafe-extern 203, unsafe-fn 1742, unsafe-impl 9; 7787 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
