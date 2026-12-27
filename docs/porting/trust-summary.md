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
| body proven | 411 | 32 | 0 | 0 | 24 | 50 | 0 | 0 | 28 | 0 | 0 | 0 | 325 | 33 | 903 |
| partly | 5 | 2 | 0 | 0 | 2 | 6 | 0 | 0 | 2 | 0 | 0 | 0 | 132 | 4 | 153 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 24 | 101 | 0 | 0 | 4 | 8 | 0 | 0 | 299 | 33 | 476 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 11 | 0 | 1 | 1 | 36 | 534 | 38 | 2 | 29 | 162 | 104 | 2 | 2391 | 61 | 3372 |
| **all** | 433 | 37 | 1 | 1 | 87 | 692 | 38 | 2 | 63 | 170 | 104 | 2 | 3149 | 131 | 4910 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 554 | 11 | 0 | 51 | 0 | 244 | 860 |
| other | 3 | 3 | 4 | 93 | 0 | 659 | 762 |
| boundary | 346 | 135 | 2 | 299 | 0 | 2332 | 3114 |
| unknown | 0 | 4 | 0 | 33 | 0 | 137 | 174 |

Provable with Verus and not proven: 306.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 359 | 32 | 0 | 0 | 24 | 50 | 0 | 0 | 28 | 0 | 0 | 0 | 325 | 35 | 853 |
| partly | 5 | 2 | 0 | 0 | 2 | 7 | 0 | 0 | 2 | 0 | 0 | 0 | 134 | 4 | 156 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 24 | 101 | 0 | 0 | 4 | 8 | 0 | 0 | 282 | 33 | 459 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 12 | 0 | 1 | 1 | 42 | 549 | 38 | 2 | 29 | 162 | 104 | 2 | 2507 | 61 | 3510 |
| **all** | 382 | 37 | 1 | 1 | 93 | 708 | 38 | 2 | 63 | 170 | 104 | 2 | 3250 | 133 | 4984 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 503 | 11 | 0 | 51 | 0 | 240 | 805 |
| other | 3 | 4 | 4 | 93 | 0 | 677 | 781 |
| boundary | 347 | 137 | 2 | 282 | 0 | 2453 | 3221 |
| unknown | 0 | 4 | 0 | 33 | 0 | 140 | 177 |

Provable with Verus and not proven: 302.

## Quality of the ledger

Classes of shipped unsafe code: 2014 by machine (133 of them unknown), 3237 by reading, 50 after an attempted proof.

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
