# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 275 | 68 | 280 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 471 | 17 | 8 | 488 | 479 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 89 | 0 | 0 | 89 | 89 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 42 | 0 | 0 | 42 | 42 |
| tracked-assume-new | 200 | 0 | 1 | 200 | 201 |
| unchecked-attribute | 94 | 0 | 0 | 94 | 94 |
| unsafe-block | 2925 | 197 | 312 | 3122 | 3237 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1525 | 109 | 71 | 1634 | 1596 |
| unsafe-impl | 11 | 0 | 0 | 11 | 11 |
| **all** | 5675 | 421 | 747 | 6096 | 6422 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2925 | 197 | 312 | 3122 | 3237 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1525 | 109 | 71 | 1634 | 1596 |
| unsafe-impl | 11 | 0 | 0 | 11 | 11 |
| **all** | 4641 | 317 | 391 | 4958 | 5032 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 411 | 32 | 0 | 0 | 24 | 50 | 0 | 0 | 28 | 0 | 0 | 0 | 308 | 0 | 853 |
| partly | 5 | 2 | 0 | 0 | 2 | 6 | 0 | 0 | 2 | 0 | 0 | 0 | 135 | 1 | 153 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 24 | 101 | 0 | 0 | 4 | 8 | 0 | 0 | 299 | 0 | 443 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 33 | 0 | 1 | 1 | 37 | 561 | 38 | 2 | 35 | 182 | 123 | 2 | 2488 | 0 | 3503 |
| **all** | 455 | 37 | 1 | 1 | 88 | 719 | 38 | 2 | 69 | 190 | 123 | 2 | 3232 | 1 | 4958 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 521 | 11 | 0 | 51 | 0 | 278 | 861 |
| other | 3 | 3 | 4 | 93 | 0 | 714 | 817 |
| boundary | 329 | 138 | 2 | 299 | 0 | 2427 | 3195 |
| unknown | 0 | 1 | 0 | 0 | 0 | 84 | 85 |

Provable with Verus and not proven: 340.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 359 | 32 | 0 | 0 | 24 | 50 | 0 | 0 | 28 | 0 | 0 | 0 | 308 | 2 | 803 |
| partly | 5 | 2 | 0 | 0 | 2 | 7 | 0 | 0 | 2 | 0 | 0 | 0 | 137 | 1 | 156 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 24 | 101 | 0 | 0 | 4 | 8 | 0 | 0 | 282 | 0 | 426 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 34 | 0 | 1 | 1 | 43 | 576 | 38 | 2 | 35 | 182 | 123 | 2 | 2604 | 0 | 3641 |
| **all** | 404 | 37 | 1 | 1 | 94 | 735 | 38 | 2 | 69 | 190 | 123 | 2 | 3333 | 3 | 5032 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 470 | 11 | 0 | 51 | 0 | 274 | 806 |
| other | 3 | 4 | 4 | 93 | 0 | 732 | 836 |
| boundary | 330 | 140 | 2 | 282 | 0 | 2548 | 3302 |
| unknown | 0 | 1 | 0 | 0 | 0 | 87 | 88 |

Provable with Verus and not proven: 336.

## Quality of the ledger

Classes of shipped unsafe code: 1934 by machine (3 of them unknown), 3365 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1125, unsafe-extern 197, unsafe-fn 420, unsafe-impl 4.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 56, unsafe-block 3443, unsafe-extern 199, unsafe-fn 1706, unsafe-impl 11; 6979 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1099 | 0 | 0 | 0 | 0 | 0 | 1099 | 660 |
| mutation | 41 | 0 | 9 | 6 | 1 | 0 | 57 | 22 |
| pbt | 384 | 0 | 0 | 0 | 0 | 117 | 501 | 869 |
