# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 3 | 64 | 278 | 67 | 281 |
| external-body | 162 | 45 | 13 | 207 | 175 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 95 | 7 | 0 | 102 | 95 |
| global-asm | 123 | 32 | 71 | 155 | 194 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 15 | 1 | 0 | 16 | 15 |
| tracked-assume-new | 37 | 14 | 0 | 51 | 37 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 3144 | 398 | 688 | 3542 | 3832 |
| unsafe-extern | 170 | 19 | 14 | 189 | 184 |
| unsafe-fn | 1344 | 229 | 161 | 1573 | 1505 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 5218 | 810 | 1225 | 6028 | 6443 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3144 | 398 | 688 | 3542 | 3832 |
| unsafe-extern | 170 | 19 | 14 | 189 | 184 |
| unsafe-fn | 1344 | 229 | 161 | 1573 | 1505 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 4667 | 646 | 863 | 5313 | 5530 |

Not in a shipped object: ghost, external-body: 3; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 0 | 34 | 0 | 0 | 0 | 5 | 5 | 0 | 1 | 0 | 0 | 0 | 568 | 613 |
| partly | 0 | 1 | 0 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 120 | 132 | 261 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 0 | 3 | 0 | 0 | 0 | 24 | 29 | 0 | 0 | 0 | 0 | 43 | 199 | 298 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 4 | 1 | 1 | 1 | 97 | 392 | 3 | 3 | 58 | 2 | 1467 | 2095 | 4134 |
| **all** | 10 | 45 | 1 | 1 | 1 | 133 | 427 | 3 | 6 | 58 | 2 | 1632 | 2994 | 5313 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 613 | 2 | 0 | 35 | 0 | 434 | 1084 |
| other | 0 | 0 | 5 | 21 | 0 | 290 | 316 |
| boundary | 0 | 127 | 2 | 43 | 0 | 1253 | 1425 |
| unknown | 0 | 132 | 0 | 199 | 0 | 2157 | 2488 |

Provable with Verus and not proven: 471.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 0 | 34 | 0 | 0 | 0 | 5 | 5 | 0 | 1 | 0 | 0 | 0 | 690 | 735 |
| partly | 0 | 1 | 0 | 0 | 0 | 6 | 31 | 0 | 2 | 0 | 0 | 92 | 132 | 264 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 0 | 1 | 0 | 0 | 0 | 23 | 25 | 0 | 0 | 0 | 0 | 37 | 173 | 259 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 14 | 12 | 1 | 1 | 1 | 100 | 496 | 3 | 4 | 69 | 2 | 1555 | 2007 | 4265 |
| **all** | 14 | 51 | 1 | 1 | 1 | 135 | 558 | 3 | 7 | 69 | 2 | 1686 | 3002 | 5530 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 735 | 33 | 0 | 31 | 0 | 491 | 1290 |
| other | 0 | 0 | 5 | 18 | 0 | 362 | 385 |
| boundary | 0 | 99 | 2 | 37 | 0 | 1348 | 1486 |
| unknown | 0 | 132 | 0 | 173 | 0 | 2064 | 2369 |

Provable with Verus and not proven: 555.

## Quality of the ledger

Classes of shipped unsafe code: 5406 by machine (3265 of them unknown), 710 by reading, 60 after an attempted proof.

No safety condition is written: unsafe-block 2014, unsafe-extern 201, unsafe-fn 574, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1572, function type 58, unsafe-block 4239, unsafe-extern 203, unsafe-fn 1735, unsafe-impl 9; 7816 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
