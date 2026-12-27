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
| body proven | 102 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 163 | 310 | 631 |
| partly | 0 | 2 | 0 | 0 | 9 | 2 | 0 | 2 | 0 | 0 | 109 | 99 | 223 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 3 | 0 | 0 | 31 | 61 | 0 | 4 | 2 | 2 | 146 | 85 | 338 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 8 | 0 | 1 | 1 | 44 | 364 | 2 | 3 | 54 | 59 | 1727 | 1579 | 3842 |
| **all** | 114 | 39 | 1 | 1 | 103 | 433 | 2 | 10 | 56 | 61 | 2147 | 2073 | 5040 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 468 | 8 | 0 | 56 | 0 | 331 | 863 |
| other | 0 | 0 | 4 | 48 | 0 | 310 | 362 |
| boundary | 163 | 116 | 2 | 149 | 0 | 1575 | 2005 |
| unknown | 0 | 99 | 0 | 85 | 0 | 1626 | 1810 |

Provable with Verus and not proven: 395.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 157 | 32 | 0 | 0 | 22 | 5 | 0 | 1 | 0 | 0 | 163 | 251 | 631 |
| partly | 5 | 2 | 0 | 0 | 9 | 2 | 0 | 2 | 0 | 0 | 96 | 99 | 215 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 3 | 0 | 0 | 46 | 63 | 0 | 4 | 18 | 2 | 147 | 59 | 346 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 41 | 294 | 2 | 2 | 35 | 59 | 1806 | 1491 | 3741 |
| **all** | 175 | 39 | 1 | 1 | 119 | 365 | 2 | 9 | 53 | 61 | 2214 | 1900 | 4939 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 468 | 13 | 0 | 73 | 0 | 312 | 866 |
| other | 0 | 0 | 4 | 64 | 0 | 230 | 298 |
| boundary | 163 | 103 | 2 | 150 | 0 | 1664 | 2082 |
| unknown | 0 | 99 | 0 | 59 | 0 | 1535 | 1693 |

Provable with Verus and not proven: 398.

## Quality of the ledger

Classes of shipped unsafe code: 4148 by machine (2162 of them unknown), 1368 by reading, 46 after an attempted proof.

No safety condition is written: unsafe-block 1570, unsafe-extern 200, unsafe-fn 497, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1576, function type 60, unsafe-block 3719, unsafe-extern 202, unsafe-fn 1639, unsafe-impl 10; 7206 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
