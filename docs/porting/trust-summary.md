# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 276 | 68 | 281 |
| external-body | 342 | 16 | 9 | 358 | 351 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 88 | 0 | 0 | 88 | 88 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 37 | 0 | 0 | 37 | 37 |
| tracked-assume-new | 163 | 0 | 1 | 163 | 164 |
| unchecked-attribute | 86 | 0 | 0 | 86 | 86 |
| unsafe-block | 3005 | 197 | 311 | 3202 | 3316 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1476 | 109 | 71 | 1585 | 1547 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 5533 | 420 | 747 | 5953 | 6280 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3005 | 197 | 311 | 3202 | 3316 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1476 | 109 | 71 | 1585 | 1547 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 4668 | 317 | 390 | 4985 | 5058 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 318 | 32 | 0 | 0 | 18 | 9 | 0 | 1 | 0 | 0 | 32 | 227 | 637 |
| partly | 0 | 2 | 0 | 0 | 9 | 4 | 0 | 2 | 0 | 0 | 163 | 43 | 223 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 1 | 0 | 0 | 18 | 76 | 0 | 4 | 2 | 2 | 204 | 68 | 379 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 27 | 388 | 37 | 12 | 88 | 78 | 1943 | 1156 | 3740 |
| **all** | 331 | 37 | 1 | 1 | 73 | 478 | 37 | 19 | 90 | 80 | 2344 | 1494 | 4985 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 605 | 6 | 0 | 43 | 0 | 274 | 928 |
| other | 0 | 4 | 4 | 68 | 0 | 398 | 474 |
| boundary | 32 | 170 | 2 | 200 | 0 | 1874 | 2278 |
| unknown | 0 | 43 | 0 | 68 | 0 | 1194 | 1305 |

Provable with Verus and not proven: 323.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 266 | 32 | 0 | 0 | 18 | 9 | 0 | 1 | 0 | 0 | 33 | 226 | 585 |
| partly | 0 | 2 | 0 | 0 | 9 | 5 | 0 | 2 | 0 | 0 | 164 | 43 | 225 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 1 | 0 | 0 | 18 | 76 | 0 | 4 | 2 | 2 | 191 | 66 | 364 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 28 | 414 | 37 | 12 | 88 | 78 | 2072 | 1137 | 3878 |
| **all** | 280 | 37 | 1 | 1 | 74 | 505 | 37 | 19 | 90 | 80 | 2462 | 1472 | 5058 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 552 | 6 | 0 | 43 | 0 | 275 | 876 |
| other | 0 | 5 | 4 | 68 | 0 | 422 | 499 |
| boundary | 33 | 171 | 2 | 187 | 0 | 2006 | 2399 |
| unknown | 0 | 43 | 0 | 66 | 0 | 1175 | 1284 |

Provable with Verus and not proven: 324.

## Quality of the ledger

Classes of shipped unsafe code: 3380 by machine (1515 of them unknown), 1945 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1380, unsafe-extern 197, unsafe-fn 450, unsafe-impl 4.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3521, unsafe-extern 199, unsafe-fn 1656, unsafe-impl 7; 7002 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
