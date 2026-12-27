# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 276 | 68 | 281 |
| external-body | 411 | 16 | 11 | 427 | 422 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 87 | 0 | 0 | 87 | 87 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 39 | 0 | 0 | 39 | 39 |
| tracked-assume-new | 171 | 0 | 1 | 171 | 172 |
| unchecked-attribute | 86 | 0 | 0 | 86 | 86 |
| unsafe-block | 3046 | 195 | 315 | 3241 | 3361 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1513 | 105 | 71 | 1618 | 1584 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 5689 | 414 | 753 | 6103 | 6442 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3046 | 195 | 315 | 3241 | 3361 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1513 | 105 | 71 | 1618 | 1584 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 4746 | 311 | 394 | 5057 | 5140 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 318 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 0 | 36 | 223 | 633 |
| partly | 0 | 2 | 0 | 0 | 9 | 1 | 0 | 2 | 0 | 0 | 0 | 285 | 43 | 342 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 0 | 18 | 93 | 0 | 4 | 2 | 2 | 0 | 229 | 66 | 420 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 25 | 430 | 37 | 12 | 90 | 78 | 2 | 2011 | 960 | 3656 |
| **all** | 332 | 37 | 1 | 1 | 71 | 530 | 37 | 19 | 92 | 80 | 2 | 2563 | 1292 | 5057 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 597 | 6 | 0 | 48 | 0 | 268 | 919 |
| other | 0 | 1 | 4 | 81 | 0 | 430 | 516 |
| boundary | 36 | 292 | 2 | 225 | 0 | 1960 | 2515 |
| unknown | 0 | 43 | 0 | 66 | 0 | 998 | 1107 |

Provable with Verus and not proven: 322.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 266 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 0 | 36 | 223 | 581 |
| partly | 0 | 2 | 0 | 0 | 9 | 1 | 0 | 2 | 0 | 0 | 0 | 298 | 43 | 355 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 0 | 18 | 93 | 0 | 4 | 2 | 2 | 0 | 215 | 66 | 406 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 26 | 447 | 37 | 12 | 91 | 78 | 2 | 2147 | 940 | 3792 |
| **all** | 281 | 37 | 1 | 1 | 72 | 547 | 37 | 19 | 93 | 80 | 2 | 2698 | 1272 | 5140 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 545 | 6 | 0 | 48 | 0 | 269 | 868 |
| other | 0 | 1 | 4 | 81 | 0 | 445 | 531 |
| boundary | 36 | 305 | 2 | 211 | 0 | 2099 | 2653 |
| unknown | 0 | 43 | 0 | 66 | 0 | 979 | 1088 |

Provable with Verus and not proven: 323.

## Quality of the ledger

Classes of shipped unsafe code: 3171 by machine (1310 of them unknown), 2234 by reading, 46 after an attempted proof.

No safety condition is written: unsafe-block 1317, unsafe-extern 197, unsafe-fn 454, unsafe-impl 4.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3564, unsafe-extern 199, unsafe-fn 1689, unsafe-impl 7; 7078 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
