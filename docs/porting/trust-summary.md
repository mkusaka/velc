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
| unsafe-block | 3117 | 398 | 688 | 3515 | 3805 |
| unsafe-extern | 170 | 19 | 14 | 189 | 184 |
| unsafe-fn | 1347 | 229 | 161 | 1576 | 1508 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 5257 | 810 | 1225 | 6067 | 6482 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3117 | 398 | 688 | 3515 | 3805 |
| unsafe-extern | 170 | 19 | 14 | 189 | 184 |
| unsafe-fn | 1347 | 229 | 161 | 1576 | 1508 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 4643 | 646 | 863 | 5289 | 5506 |

Not in a shipped object: ghost, external-body: 3; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 2 | 34 | 0 | 0 | 0 | 5 | 5 | 0 | 1 | 0 | 0 | 10 | 557 | 614 |
| partly | 0 | 1 | 0 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 138 | 139 | 286 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 0 | 6 | 0 | 0 | 0 | 26 | 38 | 0 | 0 | 2 | 0 | 66 | 188 | 326 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 1 | 90 | 374 | 3 | 2 | 58 | 2 | 1467 | 2047 | 4056 |
| **all** | 12 | 44 | 1 | 1 | 1 | 128 | 418 | 3 | 5 | 60 | 2 | 1683 | 2931 | 5289 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 604 | 2 | 0 | 59 | 0 | 395 | 1060 |
| other | 0 | 0 | 5 | 23 | 0 | 295 | 323 |
| boundary | 10 | 145 | 2 | 56 | 0 | 1259 | 1472 |
| unknown | 0 | 139 | 0 | 188 | 0 | 2107 | 2434 |

Provable with Verus and not proven: 456.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 2 | 34 | 0 | 0 | 0 | 5 | 5 | 0 | 1 | 0 | 0 | 10 | 679 | 736 |
| partly | 0 | 1 | 0 | 0 | 0 | 6 | 31 | 0 | 2 | 0 | 0 | 110 | 139 | 289 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 0 | 4 | 0 | 0 | 0 | 25 | 34 | 0 | 0 | 2 | 0 | 60 | 162 | 287 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 14 | 8 | 1 | 1 | 1 | 93 | 478 | 3 | 3 | 69 | 2 | 1555 | 1959 | 4187 |
| **all** | 16 | 50 | 1 | 1 | 1 | 130 | 549 | 3 | 6 | 71 | 2 | 1737 | 2939 | 5506 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 726 | 33 | 0 | 55 | 0 | 452 | 1266 |
| other | 0 | 0 | 5 | 20 | 0 | 367 | 392 |
| boundary | 10 | 117 | 2 | 50 | 0 | 1354 | 1533 |
| unknown | 0 | 139 | 0 | 162 | 0 | 2014 | 2315 |

Provable with Verus and not proven: 540.

## Quality of the ledger

Classes of shipped unsafe code: 5345 by machine (3202 of them unknown), 748 by reading, 59 after an attempted proof.

No safety condition is written: unsafe-block 1983, unsafe-extern 201, unsafe-fn 570, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1572, function type 58, unsafe-block 4212, unsafe-extern 203, unsafe-fn 1738, unsafe-impl 9; 7792 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
