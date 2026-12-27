# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 276 | 68 | 281 |
| external-body | 399 | 17 | 9 | 416 | 408 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 87 | 0 | 0 | 87 | 87 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 39 | 0 | 0 | 39 | 39 |
| tracked-assume-new | 171 | 0 | 1 | 171 | 172 |
| unchecked-attribute | 86 | 0 | 0 | 86 | 86 |
| unsafe-block | 2999 | 197 | 311 | 3196 | 3310 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1503 | 109 | 71 | 1612 | 1574 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 5636 | 421 | 747 | 6057 | 6383 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2999 | 197 | 311 | 3196 | 3310 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1503 | 109 | 71 | 1612 | 1574 |
| unsafe-impl | 7 | 0 | 0 | 7 | 7 |
| **all** | 4689 | 317 | 390 | 5006 | 5079 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 410 | 32 | 0 | 0 | 18 | 10 | 0 | 1 | 0 | 0 | 0 | 228 | 56 | 755 |
| partly | 5 | 2 | 0 | 0 | 9 | 6 | 0 | 2 | 0 | 0 | 0 | 166 | 8 | 198 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 0 | 25 | 93 | 0 | 4 | 3 | 2 | 0 | 236 | 10 | 379 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 9 | 0 | 1 | 1 | 30 | 448 | 37 | 12 | 90 | 80 | 2 | 2065 | 893 | 3668 |
| **all** | 429 | 37 | 1 | 1 | 83 | 558 | 37 | 19 | 93 | 82 | 2 | 2697 | 967 | 5006 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 526 | 13 | 0 | 50 | 0 | 281 | 870 |
| other | 1 | 4 | 4 | 80 | 0 | 442 | 531 |
| boundary | 228 | 173 | 2 | 239 | 0 | 2016 | 2658 |
| unknown | 0 | 8 | 0 | 10 | 0 | 929 | 947 |

Provable with Verus and not proven: 322.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 358 | 32 | 0 | 0 | 18 | 10 | 0 | 1 | 0 | 0 | 0 | 228 | 55 | 702 |
| partly | 5 | 2 | 0 | 0 | 9 | 7 | 0 | 2 | 0 | 0 | 0 | 168 | 8 | 201 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 5 | 1 | 0 | 0 | 25 | 93 | 0 | 4 | 3 | 2 | 0 | 223 | 8 | 364 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 31 | 474 | 37 | 12 | 90 | 80 | 2 | 2195 | 873 | 3806 |
| **all** | 378 | 37 | 1 | 1 | 84 | 585 | 37 | 19 | 93 | 82 | 2 | 2816 | 944 | 5079 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 473 | 13 | 0 | 50 | 0 | 282 | 818 |
| other | 1 | 5 | 4 | 80 | 0 | 466 | 556 |
| boundary | 228 | 175 | 2 | 226 | 0 | 2149 | 2780 |
| unknown | 0 | 8 | 0 | 8 | 0 | 909 | 925 |

Provable with Verus and not proven: 323.

## Quality of the ledger

Classes of shipped unsafe code: 2809 by machine (984 of them unknown), 2537 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1302, unsafe-extern 197, unsafe-fn 447, unsafe-impl 4.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3515, unsafe-extern 199, unsafe-fn 1683, unsafe-impl 7; 7023 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
