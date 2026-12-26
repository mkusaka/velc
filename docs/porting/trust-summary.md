# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 4 | 65 | 279 | 69 | 283 |
| external-body | 290 | 36 | 58 | 326 | 348 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 66 | 1 | 1 | 67 | 67 |
| global-asm | 132 | 32 | 71 | 164 | 203 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 24 | 1 | 0 | 25 | 24 |
| tracked-assume-new | 63 | 6 | 9 | 69 | 72 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 2924 | 389 | 428 | 3313 | 3352 |
| unsafe-extern | 170 | 19 | 13 | 189 | 183 |
| unsafe-fn | 1355 | 215 | 81 | 1570 | 1436 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5154 | 765 | 940 | 5919 | 6094 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2924 | 389 | 428 | 3313 | 3352 |
| unsafe-extern | 170 | 19 | 13 | 189 | 183 |
| unsafe-fn | 1355 | 215 | 81 | 1570 | 1436 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4459 | 623 | 522 | 5082 | 4981 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 5 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 105 | 452 | 618 |
| partly | 0 | 2 | 0 | 0 | 9 | 0 | 0 | 2 | 0 | 0 | 120 | 129 | 262 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 3 | 0 | 0 | 24 | 59 | 0 | 4 | 2 | 2 | 132 | 124 | 354 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 8 | 0 | 1 | 1 | 39 | 349 | 2 | 3 | 55 | 59 | 1669 | 1656 | 3842 |
| **all** | 17 | 39 | 1 | 1 | 91 | 414 | 2 | 10 | 57 | 61 | 2028 | 2361 | 5082 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 513 | 6 | 0 | 54 | 0 | 317 | 890 |
| other | 0 | 0 | 4 | 48 | 0 | 302 | 354 |
| boundary | 105 | 127 | 2 | 128 | 0 | 1517 | 1879 |
| unknown | 0 | 129 | 0 | 124 | 0 | 1706 | 1959 |

Provable with Verus and not proven: 377.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 60 | 32 | 0 | 0 | 22 | 5 | 0 | 1 | 0 | 0 | 105 | 393 | 618 |
| partly | 5 | 2 | 0 | 0 | 9 | 0 | 0 | 2 | 0 | 0 | 107 | 129 | 254 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 3 | 0 | 0 | 39 | 61 | 0 | 4 | 18 | 2 | 133 | 98 | 362 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 36 | 279 | 2 | 2 | 36 | 59 | 1748 | 1568 | 3741 |
| **all** | 78 | 39 | 1 | 1 | 107 | 346 | 2 | 9 | 54 | 61 | 2095 | 2188 | 4981 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 513 | 11 | 0 | 71 | 0 | 298 | 893 |
| other | 0 | 0 | 4 | 64 | 0 | 222 | 290 |
| boundary | 105 | 114 | 2 | 129 | 0 | 1606 | 1956 |
| unknown | 0 | 129 | 0 | 98 | 0 | 1615 | 1842 |

Provable with Verus and not proven: 380.

## Quality of the ledger

Classes of shipped unsafe code: 4462 by machine (2450 of them unknown), 1096 by reading, 46 after an attempted proof.

No safety condition is written: unsafe-block 1584, unsafe-extern 200, unsafe-fn 504, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1576, function type 60, unsafe-block 3749, unsafe-extern 202, unsafe-fn 1651, unsafe-impl 10; 7248 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
