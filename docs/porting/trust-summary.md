# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 276 | 68 | 281 |
| external-body | 334 | 17 | 9 | 351 | 343 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 86 | 0 | 0 | 86 | 86 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 38 | 0 | 0 | 38 | 38 |
| tracked-assume-new | 179 | 0 | 1 | 179 | 180 |
| unchecked-attribute | 86 | 0 | 0 | 86 | 86 |
| unsafe-block | 2949 | 197 | 311 | 3146 | 3260 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1459 | 109 | 71 | 1568 | 1530 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 5467 | 421 | 747 | 5888 | 6214 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2949 | 197 | 311 | 3146 | 3260 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1459 | 109 | 71 | 1568 | 1530 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 4595 | 317 | 390 | 4912 | 4985 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 318 | 32 | 0 | 0 | 19 | 9 | 0 | 1 | 0 | 0 | 33 | 226 | 638 |
| partly | 0 | 2 | 0 | 0 | 10 | 4 | 0 | 2 | 0 | 0 | 165 | 42 | 225 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 1 | 0 | 0 | 18 | 77 | 0 | 4 | 2 | 2 | 202 | 67 | 377 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 25 | 0 | 1 | 1 | 51 | 410 | 37 | 93 | 88 | 78 | 1959 | 997 | 3740 |
| **all** | 347 | 37 | 1 | 1 | 99 | 501 | 37 | 100 | 90 | 80 | 2361 | 1332 | 4986 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 605 | 7 | 0 | 43 | 0 | 412 | 1067 |
| other | 0 | 4 | 4 | 69 | 0 | 403 | 480 |
| boundary | 33 | 172 | 2 | 198 | 0 | 1891 | 2296 |
| unknown | 0 | 42 | 0 | 67 | 0 | 1034 | 1143 |

Provable with Verus and not proven: 462.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 266 | 32 | 0 | 0 | 19 | 9 | 0 | 1 | 0 | 0 | 34 | 225 | 586 |
| partly | 0 | 2 | 0 | 0 | 10 | 5 | 0 | 2 | 0 | 0 | 166 | 42 | 227 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 1 | 0 | 0 | 18 | 77 | 0 | 4 | 2 | 2 | 189 | 65 | 362 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 26 | 0 | 1 | 1 | 52 | 436 | 37 | 93 | 88 | 78 | 2088 | 978 | 3878 |
| **all** | 296 | 37 | 1 | 1 | 100 | 528 | 37 | 100 | 90 | 80 | 2479 | 1310 | 5059 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 552 | 7 | 0 | 43 | 0 | 413 | 1015 |
| other | 0 | 5 | 4 | 69 | 0 | 427 | 505 |
| boundary | 34 | 173 | 2 | 185 | 0 | 2023 | 2417 |
| unknown | 0 | 42 | 0 | 65 | 0 | 1015 | 1122 |

Provable with Verus and not proven: 463.

## Quality of the ledger

Classes of shipped unsafe code: 3201 by machine (1353 of them unknown), 2125 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1362, unsafe-extern 197, unsafe-fn 440, unsafe-impl 4.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3465, unsafe-extern 199, unsafe-fn 1639, unsafe-impl 7; 6929 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
