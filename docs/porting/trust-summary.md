# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 4 | 65 | 279 | 69 | 283 |
| external-body | 288 | 36 | 58 | 324 | 346 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 86 | 0 | 0 | 86 | 86 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 26 | 1 | 0 | 27 | 26 |
| tracked-assume-new | 65 | 6 | 9 | 71 | 74 |
| unchecked-attribute | 113 | 0 | 0 | 113 | 113 |
| unsafe-block | 2964 | 389 | 428 | 3353 | 3392 |
| unsafe-extern | 170 | 19 | 13 | 189 | 183 |
| unsafe-fn | 1362 | 215 | 81 | 1577 | 1443 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5203 | 765 | 940 | 5968 | 6143 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2964 | 389 | 428 | 3353 | 3392 |
| unsafe-extern | 170 | 19 | 13 | 189 | 183 |
| unsafe-fn | 1362 | 215 | 81 | 1577 | 1443 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4506 | 623 | 522 | 5129 | 5028 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 5 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 13 | 496 | 570 |
| partly | 0 | 2 | 0 | 0 | 9 | 0 | 0 | 2 | 0 | 0 | 182 | 128 | 323 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 3 | 3 | 0 | 0 | 24 | 58 | 0 | 4 | 2 | 2 | 133 | 142 | 371 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 8 | 0 | 1 | 1 | 39 | 351 | 2 | 3 | 71 | 59 | 1664 | 1660 | 3859 |
| **all** | 16 | 39 | 1 | 1 | 91 | 415 | 2 | 10 | 73 | 61 | 1994 | 2426 | 5129 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 557 | 6 | 0 | 52 | 0 | 318 | 933 |
| other | 0 | 0 | 4 | 48 | 0 | 319 | 371 |
| boundary | 13 | 189 | 2 | 129 | 0 | 1512 | 1845 |
| unknown | 0 | 128 | 0 | 142 | 0 | 1710 | 1980 |

Provable with Verus and not proven: 376.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 60 | 32 | 0 | 0 | 22 | 5 | 0 | 1 | 0 | 0 | 13 | 437 | 570 |
| partly | 5 | 2 | 0 | 0 | 9 | 0 | 0 | 2 | 0 | 0 | 169 | 128 | 315 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 3 | 3 | 0 | 0 | 39 | 60 | 0 | 4 | 18 | 2 | 134 | 116 | 379 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 36 | 281 | 2 | 2 | 52 | 59 | 1743 | 1572 | 3758 |
| **all** | 77 | 39 | 1 | 1 | 107 | 347 | 2 | 9 | 70 | 61 | 2061 | 2253 | 5028 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 557 | 11 | 0 | 69 | 0 | 299 | 936 |
| other | 0 | 0 | 4 | 64 | 0 | 239 | 307 |
| boundary | 13 | 176 | 2 | 130 | 0 | 1601 | 1922 |
| unknown | 0 | 128 | 0 | 116 | 0 | 1619 | 1863 |

Provable with Verus and not proven: 379.

## Quality of the ledger

Classes of shipped unsafe code: 4538 by machine (2515 of them unknown), 1067 by reading, 46 after an attempted proof.

No safety condition is written: unsafe-block 1586, unsafe-extern 200, unsafe-fn 508, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1576, function type 60, unsafe-block 3789, unsafe-extern 202, unsafe-fn 1658, unsafe-impl 10; 7295 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
