# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 276 | 68 | 281 |
| external-body | 407 | 16 | 11 | 423 | 418 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 87 | 0 | 0 | 87 | 87 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 39 | 0 | 0 | 39 | 39 |
| tracked-assume-new | 171 | 0 | 1 | 171 | 172 |
| unchecked-attribute | 86 | 0 | 0 | 86 | 86 |
| unsafe-block | 3044 | 195 | 315 | 3239 | 3359 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1510 | 105 | 71 | 1615 | 1581 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 5680 | 414 | 753 | 6094 | 6433 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3044 | 195 | 315 | 3239 | 3359 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1510 | 105 | 71 | 1615 | 1581 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 4741 | 311 | 394 | 5052 | 5135 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 318 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 0 | 34 | 223 | 631 |
| partly | 0 | 2 | 0 | 0 | 9 | 1 | 0 | 2 | 0 | 0 | 0 | 280 | 43 | 337 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 0 | 18 | 92 | 0 | 4 | 2 | 2 | 0 | 229 | 66 | 419 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 34 | 431 | 37 | 12 | 90 | 76 | 2 | 2006 | 960 | 3659 |
| **all** | 332 | 37 | 1 | 1 | 80 | 530 | 37 | 19 | 92 | 78 | 2 | 2551 | 1292 | 5052 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 597 | 6 | 0 | 48 | 0 | 279 | 930 |
| other | 0 | 1 | 4 | 80 | 0 | 431 | 516 |
| boundary | 34 | 287 | 2 | 225 | 0 | 1951 | 2499 |
| unknown | 0 | 43 | 0 | 66 | 0 | 998 | 1107 |

Provable with Verus and not proven: 333.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 266 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 0 | 34 | 223 | 579 |
| partly | 0 | 2 | 0 | 0 | 9 | 1 | 0 | 2 | 0 | 0 | 0 | 293 | 43 | 350 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 0 | 18 | 92 | 0 | 4 | 2 | 2 | 0 | 215 | 66 | 405 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 35 | 448 | 37 | 12 | 91 | 76 | 2 | 2142 | 940 | 3795 |
| **all** | 281 | 37 | 1 | 1 | 81 | 547 | 37 | 19 | 93 | 78 | 2 | 2686 | 1272 | 5135 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 545 | 6 | 0 | 48 | 0 | 280 | 879 |
| other | 0 | 1 | 4 | 80 | 0 | 446 | 531 |
| boundary | 34 | 300 | 2 | 211 | 0 | 2090 | 2637 |
| unknown | 0 | 43 | 0 | 66 | 0 | 979 | 1088 |

Provable with Verus and not proven: 334.

## Quality of the ledger

Classes of shipped unsafe code: 3173 by machine (1310 of them unknown), 2227 by reading, 46 after an attempted proof.

No safety condition is written: unsafe-block 1320, unsafe-extern 197, unsafe-fn 454, unsafe-impl 4.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3562, unsafe-extern 199, unsafe-fn 1686, unsafe-impl 7; 7073 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
