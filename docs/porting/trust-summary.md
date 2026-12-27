# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 275 | 68 | 280 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 508 | 17 | 8 | 525 | 516 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 89 | 0 | 0 | 89 | 89 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 43 | 0 | 0 | 43 | 43 |
| tracked-assume-new | 205 | 0 | 1 | 205 | 206 |
| unchecked-attribute | 107 | 0 | 0 | 107 | 107 |
| unsafe-block | 2890 | 197 | 312 | 3087 | 3202 |
| unsafe-extern | 175 | 11 | 8 | 186 | 183 |
| unsafe-fn | 1518 | 109 | 71 | 1627 | 1589 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5697 | 421 | 746 | 6118 | 6443 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2890 | 197 | 312 | 3087 | 3202 |
| unsafe-extern | 175 | 11 | 8 | 186 | 183 |
| unsafe-fn | 1518 | 109 | 71 | 1627 | 1589 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4593 | 317 | 391 | 4910 | 4984 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 411 | 32 | 0 | 0 | 24 | 50 | 0 | 0 | 28 | 0 | 0 | 0 | 308 | 0 | 853 |
| partly | 5 | 2 | 0 | 0 | 2 | 6 | 0 | 0 | 2 | 0 | 0 | 0 | 136 | 0 | 153 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 30 | 101 | 0 | 0 | 6 | 12 | 2 | 7 | 311 | 0 | 476 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 33 | 0 | 1 | 1 | 37 | 561 | 38 | 2 | 35 | 182 | 123 | 2 | 2488 | 0 | 3503 |
| **all** | 455 | 37 | 1 | 1 | 88 | 719 | 38 | 2 | 69 | 190 | 123 | 2 | 3233 | 0 | 4958 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 521 | 11 | 0 | 51 | 0 | 278 | 861 |
| other | 3 | 3 | 4 | 93 | 0 | 714 | 817 |
| boundary | 329 | 139 | 2 | 299 | 0 | 2427 | 3196 |
| unknown | 0 | 0 | 0 | 0 | 0 | 84 | 84 |

Provable with Verus and not proven: 315.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 359 | 32 | 0 | 0 | 24 | 50 | 0 | 0 | 28 | 0 | 0 | 0 | 308 | 2 | 803 |
| partly | 5 | 2 | 0 | 0 | 2 | 7 | 0 | 0 | 2 | 0 | 0 | 0 | 138 | 0 | 156 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 30 | 101 | 0 | 0 | 6 | 12 | 2 | 7 | 294 | 0 | 459 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 34 | 0 | 1 | 1 | 43 | 576 | 38 | 2 | 35 | 182 | 123 | 2 | 2604 | 0 | 3641 |
| **all** | 404 | 37 | 1 | 1 | 94 | 735 | 38 | 2 | 69 | 190 | 123 | 2 | 3334 | 2 | 5032 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 470 | 11 | 0 | 51 | 0 | 274 | 806 |
| other | 3 | 4 | 4 | 93 | 0 | 732 | 836 |
| boundary | 330 | 141 | 2 | 282 | 0 | 2548 | 3303 |
| unknown | 0 | 0 | 0 | 0 | 0 | 87 | 87 |

Provable with Verus and not proven: 311.

## Quality of the ledger

Classes of shipped unsafe code: 1933 by machine (2 of them unknown), 3366 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1065, unsafe-extern 192, unsafe-fn 402, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 55, unsafe-block 3408, unsafe-extern 194, unsafe-fn 1699, unsafe-impl 10; 6930 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1099 | 0 | 0 | 0 | 0 | 0 | 1099 | 660 |
| mutation | 41 | 0 | 9 | 6 | 1 | 0 | 57 | 22 |
| pbt | 416 | 0 | 0 | 0 | 0 | 122 | 538 | 934 |
