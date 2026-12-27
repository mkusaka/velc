# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 276 | 68 | 281 |
| external-body | 344 | 16 | 11 | 360 | 355 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 88 | 0 | 0 | 88 | 88 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 37 | 0 | 0 | 37 | 37 |
| tracked-assume-new | 164 | 0 | 1 | 164 | 165 |
| unchecked-attribute | 86 | 0 | 0 | 86 | 86 |
| unsafe-block | 3004 | 195 | 315 | 3199 | 3319 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1474 | 105 | 71 | 1579 | 1545 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 5533 | 414 | 753 | 5947 | 6286 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3004 | 195 | 315 | 3199 | 3319 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1474 | 105 | 71 | 1579 | 1545 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 4665 | 311 | 394 | 4976 | 5059 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 318 | 32 | 0 | 0 | 18 | 9 | 0 | 1 | 0 | 0 | 13 | 227 | 618 |
| partly | 0 | 2 | 0 | 0 | 9 | 2 | 0 | 2 | 0 | 0 | 182 | 43 | 240 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 1 | 0 | 0 | 18 | 77 | 0 | 4 | 2 | 2 | 204 | 68 | 380 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 27 | 384 | 37 | 12 | 88 | 78 | 1937 | 1158 | 3732 |
| **all** | 331 | 37 | 1 | 1 | 73 | 473 | 37 | 19 | 90 | 80 | 2338 | 1496 | 4976 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 605 | 6 | 0 | 44 | 0 | 274 | 929 |
| other | 0 | 2 | 4 | 68 | 0 | 394 | 468 |
| boundary | 13 | 189 | 2 | 200 | 0 | 1868 | 2272 |
| unknown | 0 | 43 | 0 | 68 | 0 | 1196 | 1307 |

Provable with Verus and not proven: 324.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 266 | 32 | 0 | 0 | 18 | 9 | 0 | 1 | 0 | 0 | 13 | 227 | 566 |
| partly | 0 | 2 | 0 | 0 | 9 | 2 | 0 | 2 | 0 | 0 | 195 | 43 | 253 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 1 | 0 | 0 | 18 | 77 | 0 | 4 | 2 | 2 | 192 | 66 | 366 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 28 | 401 | 37 | 12 | 89 | 78 | 2072 | 1139 | 3868 |
| **all** | 280 | 37 | 1 | 1 | 74 | 490 | 37 | 19 | 91 | 80 | 2474 | 1475 | 5059 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 553 | 6 | 0 | 44 | 0 | 275 | 878 |
| other | 0 | 2 | 4 | 68 | 0 | 409 | 483 |
| boundary | 13 | 202 | 2 | 188 | 0 | 2006 | 2411 |
| unknown | 0 | 43 | 0 | 66 | 0 | 1178 | 1287 |

Provable with Verus and not proven: 325.

## Quality of the ledger

Classes of shipped unsafe code: 3384 by machine (1518 of them unknown), 1936 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1379, unsafe-extern 197, unsafe-fn 447, unsafe-impl 4.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3522, unsafe-extern 199, unsafe-fn 1650, unsafe-impl 7; 6997 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
