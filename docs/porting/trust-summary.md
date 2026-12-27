# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 63 | 276 | 68 | 281 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 468 | 17 | 9 | 485 | 477 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 89 | 0 | 0 | 89 | 89 |
| global-asm | 143 | 23 | 71 | 166 | 214 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 42 | 0 | 0 | 42 | 42 |
| tracked-assume-new | 202 | 0 | 1 | 202 | 203 |
| unchecked-attribute | 94 | 0 | 0 | 94 | 94 |
| unsafe-block | 2922 | 197 | 311 | 3119 | 3233 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1524 | 109 | 71 | 1633 | 1595 |
| unsafe-impl | 11 | 0 | 0 | 11 | 11 |
| **all** | 5684 | 421 | 747 | 6105 | 6431 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2922 | 197 | 311 | 3119 | 3233 |
| unsafe-extern | 180 | 11 | 8 | 191 | 188 |
| unsafe-fn | 1524 | 109 | 71 | 1633 | 1595 |
| unsafe-impl | 11 | 0 | 0 | 11 | 11 |
| **all** | 4637 | 317 | 390 | 4954 | 5027 |

Not in a shipped object: ghost, external-body: 6; ghost, external-spec: 1; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 411 | 32 | 0 | 0 | 23 | 48 | 0 | 0 | 28 | 0 | 0 | 0 | 280 | 822 |
| partly | 5 | 2 | 0 | 0 | 3 | 8 | 0 | 0 | 2 | 0 | 0 | 0 | 159 | 179 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 24 | 101 | 0 | 0 | 4 | 8 | 0 | 0 | 298 | 442 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 33 | 0 | 1 | 1 | 37 | 561 | 38 | 2 | 35 | 182 | 123 | 2 | 2490 | 3505 |
| **all** | 455 | 37 | 1 | 1 | 88 | 719 | 38 | 2 | 69 | 190 | 123 | 2 | 3229 | 4954 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 520 | 12 | 0 | 51 | 0 | 278 | 861 |
| other | 1 | 5 | 4 | 93 | 0 | 714 | 817 |
| boundary | 301 | 162 | 2 | 298 | 0 | 2429 | 3192 |
| unknown | 0 | 0 | 0 | 0 | 0 | 84 | 84 |

Provable with Verus and not proven: 341.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 359 | 32 | 0 | 0 | 23 | 48 | 0 | 0 | 28 | 0 | 0 | 0 | 279 | 769 |
| partly | 5 | 2 | 0 | 0 | 3 | 9 | 0 | 0 | 2 | 0 | 0 | 0 | 161 | 182 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 24 | 101 | 0 | 0 | 4 | 8 | 0 | 0 | 283 | 427 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 34 | 0 | 1 | 1 | 43 | 576 | 38 | 2 | 35 | 182 | 123 | 2 | 2606 | 3643 |
| **all** | 404 | 37 | 1 | 1 | 94 | 735 | 38 | 2 | 69 | 190 | 123 | 2 | 3331 | 5027 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 467 | 12 | 0 | 51 | 0 | 274 | 804 |
| other | 1 | 6 | 4 | 93 | 0 | 732 | 836 |
| boundary | 301 | 164 | 2 | 283 | 0 | 2550 | 3300 |
| unknown | 0 | 0 | 0 | 0 | 0 | 87 | 87 |

Provable with Verus and not proven: 337.

## Quality of the ledger

Classes of shipped unsafe code: 1932 by machine (0 of them unknown), 3362 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 1127, unsafe-extern 197, unsafe-fn 423, unsafe-impl 4.

Every `unsafe` keyword in `crates/`: attribute 1564, function type 56, unsafe-block 3439, unsafe-extern 199, unsafe-fn 1705, unsafe-impl 11; 6974 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-ldso/src/Scrt1_x86_64.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1099 | 0 | 0 | 0 | 0 | 0 | 1099 | 658 |
| mutation | 41 | 0 | 9 | 6 | 1 | 0 | 57 | 22 |
| pbt | 382 | 0 | 0 | 0 | 0 | 117 | 499 | 870 |
