# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 3 | 64 | 278 | 67 | 281 |
| external-body | 182 | 45 | 13 | 227 | 195 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 93 | 7 | 0 | 100 | 93 |
| global-asm | 123 | 32 | 71 | 155 | 194 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 15 | 1 | 0 | 16 | 15 |
| tracked-assume-new | 39 | 14 | 0 | 53 | 39 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 3100 | 398 | 688 | 3498 | 3788 |
| unsafe-extern | 170 | 19 | 14 | 189 | 184 |
| unsafe-fn | 1332 | 229 | 161 | 1561 | 1493 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 5182 | 810 | 1225 | 5992 | 6407 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3100 | 398 | 688 | 3498 | 3788 |
| unsafe-extern | 170 | 19 | 14 | 189 | 184 |
| unsafe-fn | 1332 | 229 | 161 | 1561 | 1493 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 4611 | 646 | 863 | 5257 | 5474 |

Not in a shipped object: ghost, external-body: 3; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 0 | 34 | 0 | 0 | 0 | 5 | 5 | 0 | 1 | 0 | 0 | 4 | 557 | 606 |
| partly | 0 | 1 | 0 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 122 | 131 | 262 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 0 | 3 | 0 | 0 | 0 | 26 | 30 | 0 | 0 | 2 | 0 | 50 | 178 | 289 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 4 | 1 | 1 | 1 | 97 | 392 | 3 | 3 | 58 | 2 | 1474 | 2047 | 4093 |
| **all** | 10 | 45 | 1 | 1 | 1 | 135 | 428 | 3 | 6 | 60 | 2 | 1652 | 2913 | 5257 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 602 | 2 | 0 | 38 | 0 | 433 | 1075 |
| other | 0 | 0 | 5 | 23 | 0 | 295 | 323 |
| boundary | 4 | 129 | 2 | 50 | 0 | 1256 | 1441 |
| unknown | 0 | 131 | 0 | 178 | 0 | 2109 | 2418 |

Provable with Verus and not proven: 473.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 0 | 34 | 0 | 0 | 0 | 5 | 5 | 0 | 1 | 0 | 0 | 4 | 679 | 728 |
| partly | 0 | 1 | 0 | 0 | 0 | 6 | 31 | 0 | 2 | 0 | 0 | 94 | 131 | 265 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 0 | 1 | 0 | 0 | 0 | 25 | 26 | 0 | 0 | 2 | 0 | 44 | 152 | 250 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 14 | 12 | 1 | 1 | 1 | 100 | 496 | 3 | 4 | 69 | 2 | 1562 | 1959 | 4224 |
| **all** | 14 | 51 | 1 | 1 | 1 | 137 | 559 | 3 | 7 | 71 | 2 | 1706 | 2921 | 5474 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 724 | 33 | 0 | 34 | 0 | 490 | 1281 |
| other | 0 | 0 | 5 | 20 | 0 | 367 | 392 |
| boundary | 4 | 101 | 2 | 44 | 0 | 1351 | 1502 |
| unknown | 0 | 131 | 0 | 152 | 0 | 2016 | 2299 |

Provable with Verus and not proven: 557.

## Quality of the ledger

Classes of shipped unsafe code: 5324 by machine (3184 of them unknown), 736 by reading, 60 after an attempted proof.

No safety condition is written: unsafe-block 1983, unsafe-extern 201, unsafe-fn 570, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1572, function type 58, unsafe-block 4195, unsafe-extern 203, unsafe-fn 1723, unsafe-impl 9; 7760 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
