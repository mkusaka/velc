# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 3 | 64 | 278 | 67 | 281 |
| external-body | 268 | 34 | 65 | 302 | 333 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 114 | 3 | 1 | 117 | 115 |
| global-asm | 123 | 32 | 71 | 155 | 194 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 33 | 1 | 0 | 34 | 33 |
| tracked-assume-new | 140 | 6 | 9 | 146 | 149 |
| unchecked-attribute | 88 | 0 | 0 | 88 | 88 |
| unsafe-block | 2948 | 395 | 434 | 3343 | 3382 |
| unsafe-extern | 170 | 19 | 13 | 189 | 183 |
| unsafe-fn | 1369 | 224 | 87 | 1593 | 1456 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5267 | 779 | 958 | 6046 | 6225 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2948 | 395 | 434 | 3343 | 3382 |
| unsafe-extern | 170 | 19 | 13 | 189 | 183 |
| unsafe-fn | 1369 | 224 | 87 | 1593 | 1456 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4497 | 638 | 534 | 5135 | 5031 |

Not in a shipped object: ghost, external-body: 3; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 318 | 34 | 0 | 0 | 0 | 0 | 5 | 0 | 1 | 0 | 0 | 16 | 277 | 651 |
| partly | 0 | 1 | 0 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 141 | 49 | 199 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 6 | 6 | 0 | 0 | 0 | 24 | 54 | 0 | 0 | 2 | 0 | 158 | 106 | 356 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 1 | 45 | 356 | 3 | 2 | 55 | 2 | 1674 | 1772 | 3922 |
| **all** | 334 | 44 | 1 | 1 | 1 | 76 | 416 | 3 | 5 | 57 | 2 | 1991 | 2204 | 5135 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 635 | 2 | 0 | 91 | 0 | 338 | 1066 |
| other | 0 | 0 | 5 | 24 | 0 | 296 | 325 |
| boundary | 16 | 148 | 2 | 135 | 0 | 1462 | 1763 |
| unknown | 0 | 49 | 0 | 106 | 0 | 1826 | 1981 |

Provable with Verus and not proven: 431.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 321 | 34 | 0 | 0 | 0 | 4 | 5 | 0 | 1 | 0 | 0 | 16 | 259 | 640 |
| partly | 5 | 1 | 0 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 128 | 49 | 191 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 6 | 6 | 0 | 0 | 0 | 39 | 56 | 0 | 0 | 18 | 0 | 144 | 106 | 375 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 11 | 0 | 1 | 1 | 1 | 42 | 286 | 3 | 1 | 36 | 2 | 1745 | 1689 | 3818 |
| **all** | 343 | 44 | 1 | 1 | 1 | 92 | 348 | 3 | 4 | 54 | 2 | 2035 | 2103 | 5031 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 624 | 7 | 0 | 108 | 0 | 319 | 1058 |
| other | 0 | 0 | 5 | 40 | 0 | 216 | 261 |
| boundary | 16 | 135 | 2 | 121 | 0 | 1543 | 1817 |
| unknown | 0 | 49 | 0 | 106 | 0 | 1740 | 1895 |

Provable with Verus and not proven: 434.

## Quality of the ledger

Classes of shipped unsafe code: 4310 by machine (2261 of them unknown), 1308 by reading, 51 after an attempted proof.

No safety condition is written: unsafe-block 1562, unsafe-extern 200, unsafe-fn 486, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1573, function type 58, unsafe-block 3785, unsafe-extern 202, unsafe-fn 1680, unsafe-impl 10; 7308 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
