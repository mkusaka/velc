# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 4 | 65 | 279 | 69 | 283 |
| external-body | 280 | 36 | 58 | 316 | 338 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 66 | 1 | 1 | 67 | 67 |
| global-asm | 132 | 32 | 71 | 164 | 203 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 24 | 1 | 0 | 25 | 24 |
| tracked-assume-new | 63 | 6 | 9 | 69 | 72 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 2894 | 389 | 428 | 3283 | 3322 |
| unsafe-extern | 170 | 19 | 13 | 189 | 183 |
| unsafe-fn | 1343 | 215 | 81 | 1558 | 1424 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5102 | 765 | 940 | 5867 | 6042 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2894 | 389 | 428 | 3283 | 3322 |
| unsafe-extern | 170 | 19 | 13 | 189 | 183 |
| unsafe-fn | 1343 | 215 | 81 | 1558 | 1424 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4417 | 623 | 522 | 5040 | 4939 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 5 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 157 | 413 | 631 |
| partly | 0 | 2 | 0 | 0 | 9 | 2 | 0 | 2 | 0 | 0 | 107 | 101 | 223 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 3 | 0 | 0 | 24 | 61 | 0 | 4 | 2 | 2 | 135 | 103 | 338 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 8 | 0 | 1 | 1 | 39 | 349 | 2 | 3 | 54 | 59 | 1692 | 1634 | 3842 |
| **all** | 17 | 39 | 1 | 1 | 91 | 418 | 2 | 10 | 56 | 61 | 2093 | 2251 | 5040 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 474 | 8 | 0 | 56 | 0 | 317 | 855 |
| other | 0 | 0 | 4 | 48 | 0 | 302 | 354 |
| boundary | 157 | 114 | 2 | 131 | 0 | 1540 | 1944 |
| unknown | 0 | 101 | 0 | 103 | 0 | 1683 | 1887 |

Provable with Verus and not proven: 381.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 60 | 32 | 0 | 0 | 22 | 5 | 0 | 1 | 0 | 0 | 157 | 354 | 631 |
| partly | 5 | 2 | 0 | 0 | 9 | 2 | 0 | 2 | 0 | 0 | 94 | 101 | 215 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 3 | 0 | 0 | 39 | 63 | 0 | 4 | 18 | 2 | 136 | 77 | 346 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 36 | 279 | 2 | 2 | 35 | 59 | 1771 | 1546 | 3741 |
| **all** | 78 | 39 | 1 | 1 | 107 | 350 | 2 | 9 | 53 | 61 | 2160 | 2078 | 4939 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 474 | 13 | 0 | 73 | 0 | 298 | 858 |
| other | 0 | 0 | 4 | 64 | 0 | 222 | 290 |
| boundary | 157 | 101 | 2 | 132 | 0 | 1629 | 2021 |
| unknown | 0 | 101 | 0 | 77 | 0 | 1592 | 1770 |

Provable with Verus and not proven: 384.

## Quality of the ledger

Classes of shipped unsafe code: 4328 by machine (2340 of them unknown), 1188 by reading, 46 after an attempted proof.

No safety condition is written: unsafe-block 1570, unsafe-extern 200, unsafe-fn 497, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1576, function type 60, unsafe-block 3719, unsafe-extern 202, unsafe-fn 1639, unsafe-impl 10; 7206 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
