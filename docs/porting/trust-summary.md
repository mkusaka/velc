# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 4 | 65 | 279 | 69 | 283 |
| external-body | 287 | 34 | 65 | 321 | 352 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 85 | 1 | 1 | 86 | 86 |
| global-asm | 132 | 32 | 71 | 164 | 203 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 24 | 1 | 0 | 25 | 24 |
| tracked-assume-new | 148 | 6 | 9 | 154 | 157 |
| unchecked-attribute | 88 | 0 | 0 | 88 | 88 |
| unsafe-block | 2883 | 395 | 434 | 3278 | 3317 |
| unsafe-extern | 170 | 19 | 13 | 189 | 183 |
| unsafe-fn | 1358 | 224 | 87 | 1582 | 1445 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5190 | 778 | 959 | 5968 | 6149 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2883 | 395 | 434 | 3278 | 3317 |
| unsafe-extern | 170 | 19 | 13 | 189 | 183 |
| unsafe-fn | 1358 | 224 | 87 | 1582 | 1445 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4421 | 638 | 534 | 5059 | 4955 |

Not in a shipped object: ghost, external-body: 4; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 318 | 32 | 0 | 0 | 18 | 5 | 0 | 1 | 0 | 0 | 17 | 209 | 600 |
| partly | 0 | 2 | 0 | 0 | 9 | 0 | 0 | 2 | 0 | 0 | 162 | 46 | 221 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 3 | 0 | 0 | 24 | 61 | 0 | 4 | 2 | 2 | 183 | 73 | 356 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 8 | 0 | 1 | 1 | 37 | 377 | 37 | 12 | 78 | 74 | 1810 | 1441 | 3876 |
| **all** | 330 | 39 | 1 | 1 | 89 | 444 | 37 | 19 | 80 | 76 | 2174 | 1769 | 5059 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 583 | 6 | 0 | 53 | 0 | 313 | 955 |
| other | 0 | 0 | 4 | 51 | 0 | 338 | 393 |
| boundary | 17 | 169 | 2 | 179 | 0 | 1738 | 2105 |
| unknown | 0 | 46 | 0 | 73 | 0 | 1487 | 1606 |

Provable with Verus and not proven: 372.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 321 | 32 | 0 | 0 | 22 | 5 | 0 | 1 | 0 | 0 | 17 | 191 | 589 |
| partly | 5 | 2 | 0 | 0 | 9 | 0 | 0 | 2 | 0 | 0 | 149 | 46 | 213 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 4 | 3 | 0 | 0 | 39 | 63 | 0 | 4 | 18 | 2 | 169 | 73 | 375 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 34 | 307 | 37 | 11 | 59 | 74 | 1881 | 1358 | 3772 |
| **all** | 339 | 39 | 1 | 1 | 105 | 376 | 37 | 18 | 77 | 76 | 2218 | 1668 | 4955 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 572 | 11 | 0 | 70 | 0 | 294 | 947 |
| other | 0 | 0 | 4 | 67 | 0 | 258 | 329 |
| boundary | 17 | 156 | 2 | 165 | 0 | 1819 | 2159 |
| unknown | 0 | 46 | 0 | 73 | 0 | 1401 | 1520 |

Provable with Verus and not proven: 375.

## Quality of the ledger

Classes of shipped unsafe code: 3802 by machine (1826 of them unknown), 1745 by reading, 46 after an attempted proof.

No safety condition is written: unsafe-block 1511, unsafe-extern 200, unsafe-fn 473, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1576, function type 60, unsafe-block 3720, unsafe-extern 202, unsafe-fn 1669, unsafe-impl 10; 7237 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
