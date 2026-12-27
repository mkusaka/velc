# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 276 | 68 | 281 |
| external-body | 343 | 17 | 9 | 360 | 352 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 88 | 0 | 0 | 88 | 88 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 37 | 0 | 0 | 37 | 37 |
| tracked-assume-new | 163 | 0 | 1 | 163 | 164 |
| unchecked-attribute | 86 | 0 | 0 | 86 | 86 |
| unsafe-block | 3006 | 197 | 311 | 3203 | 3317 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1476 | 109 | 71 | 1585 | 1547 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 5535 | 421 | 747 | 5956 | 6282 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3006 | 197 | 311 | 3203 | 3317 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1476 | 109 | 71 | 1585 | 1547 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 4669 | 317 | 390 | 4986 | 5059 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 318 | 32 | 0 | 0 | 18 | 9 | 0 | 1 | 0 | 0 | 33 | 227 | 638 |
| partly | 0 | 2 | 0 | 0 | 9 | 4 | 0 | 2 | 0 | 0 | 165 | 43 | 225 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 1 | 0 | 0 | 18 | 77 | 0 | 4 | 2 | 2 | 201 | 68 | 377 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 27 | 388 | 37 | 12 | 88 | 78 | 1943 | 1156 | 3740 |
| **all** | 331 | 37 | 1 | 1 | 73 | 479 | 37 | 19 | 90 | 80 | 2344 | 1494 | 4986 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 605 | 6 | 0 | 43 | 0 | 274 | 928 |
| other | 0 | 4 | 4 | 69 | 0 | 398 | 475 |
| boundary | 33 | 172 | 2 | 197 | 0 | 1874 | 2278 |
| unknown | 0 | 43 | 0 | 68 | 0 | 1194 | 1305 |

Provable with Verus and not proven: 323.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 266 | 32 | 0 | 0 | 18 | 9 | 0 | 1 | 0 | 0 | 34 | 226 | 586 |
| partly | 0 | 2 | 0 | 0 | 9 | 5 | 0 | 2 | 0 | 0 | 166 | 43 | 227 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 1 | 0 | 0 | 18 | 77 | 0 | 4 | 2 | 2 | 188 | 66 | 362 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 28 | 414 | 37 | 12 | 88 | 78 | 2072 | 1137 | 3878 |
| **all** | 280 | 37 | 1 | 1 | 74 | 506 | 37 | 19 | 90 | 80 | 2462 | 1472 | 5059 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 552 | 6 | 0 | 43 | 0 | 275 | 876 |
| other | 0 | 5 | 4 | 69 | 0 | 422 | 500 |
| boundary | 34 | 173 | 2 | 184 | 0 | 2006 | 2399 |
| unknown | 0 | 43 | 0 | 66 | 0 | 1175 | 1284 |

Provable with Verus and not proven: 324.

## Quality of the ledger

Classes of shipped unsafe code: 3380 by machine (1515 of them unknown), 1946 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1380, unsafe-extern 197, unsafe-fn 450, unsafe-impl 4.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3522, unsafe-extern 199, unsafe-fn 1656, unsafe-impl 7; 7003 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
