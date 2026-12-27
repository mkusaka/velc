# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 277 | 68 | 282 |
| external-body | 303 | 12 | 8 | 315 | 311 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 88 | 0 | 0 | 88 | 88 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 25 | 0 | 0 | 25 | 25 |
| tracked-assume-new | 153 | 0 | 1 | 153 | 154 |
| unchecked-attribute | 88 | 0 | 0 | 88 | 88 |
| unsafe-block | 3036 | 213 | 311 | 3249 | 3347 |
| unsafe-extern | 178 | 11 | 8 | 189 | 186 |
| unsafe-fn | 1474 | 112 | 70 | 1586 | 1544 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5502 | 435 | 746 | 5937 | 6248 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3036 | 213 | 311 | 3249 | 3347 |
| unsafe-extern | 178 | 11 | 8 | 189 | 186 |
| unsafe-fn | 1474 | 112 | 70 | 1586 | 1544 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4698 | 336 | 389 | 5034 | 5087 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 318 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 36 | 198 | 608 |
| partly | 0 | 2 | 0 | 0 | 9 | 2 | 0 | 2 | 0 | 0 | 145 | 46 | 206 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 1 | 0 | 0 | 18 | 59 | 0 | 4 | 2 | 2 | 184 | 73 | 347 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 8 | 0 | 1 | 1 | 37 | 383 | 37 | 12 | 73 | 74 | 1817 | 1424 | 3867 |
| **all** | 330 | 37 | 1 | 1 | 83 | 450 | 37 | 19 | 75 | 76 | 2184 | 1741 | 5034 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 572 | 6 | 0 | 44 | 0 | 315 | 937 |
| other | 0 | 2 | 4 | 50 | 0 | 342 | 398 |
| boundary | 36 | 152 | 2 | 180 | 0 | 1745 | 2115 |
| unknown | 0 | 46 | 0 | 73 | 0 | 1465 | 1584 |

Provable with Verus and not proven: 365.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 266 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 37 | 198 | 557 |
| partly | 0 | 2 | 0 | 0 | 9 | 3 | 0 | 2 | 0 | 0 | 147 | 46 | 209 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 1 | 0 | 0 | 18 | 59 | 0 | 4 | 2 | 2 | 170 | 73 | 333 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 38 | 408 | 37 | 13 | 73 | 74 | 1926 | 1401 | 3982 |
| **all** | 280 | 37 | 1 | 1 | 84 | 476 | 37 | 20 | 75 | 76 | 2282 | 1718 | 5087 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 520 | 6 | 0 | 44 | 0 | 324 | 894 |
| other | 0 | 3 | 4 | 50 | 0 | 359 | 416 |
| boundary | 37 | 154 | 2 | 166 | 0 | 1857 | 2216 |
| unknown | 0 | 46 | 0 | 73 | 0 | 1442 | 1561 |

Provable with Verus and not proven: 374.

## Quality of the ledger

Classes of shipped unsafe code: 3755 by machine (1798 of them unknown), 1622 by reading, 46 after an attempted proof.

No safety condition is written: unsafe-block 1479, unsafe-extern 195, unsafe-fn 473, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3568, unsafe-extern 197, unsafe-fn 1656, unsafe-impl 10; 7050 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
