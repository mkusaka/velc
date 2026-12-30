# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 65 | 280 | 70 | 285 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 499 | 17 | 12 | 516 | 511 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 70 | 0 | 0 | 70 | 70 |
| global-asm | 136 | 23 | 71 | 159 | 207 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 44 | 0 | 0 | 44 | 44 |
| tracked-assume-new | 181 | 0 | 1 | 181 | 182 |
| unchecked-attribute | 250 | 0 | 0 | 250 | 250 |
| unsafe-block | 2950 | 178 | 310 | 3128 | 3260 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1597 | 96 | 68 | 1693 | 1665 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5908 | 391 | 748 | 6299 | 6656 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2950 | 178 | 310 | 3128 | 3260 |
| unsafe-extern | 162 | 11 | 6 | 173 | 168 |
| unsafe-fn | 1597 | 96 | 68 | 1693 | 1665 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4719 | 285 | 384 | 5004 | 5103 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 440 | 33 | 0 | 0 | 26 | 55 | 0 | 0 | 27 | 1 | 2 | 6 | 441 | 2 | 1033 |
| partly | 5 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 8 | 4 | 0 | 159 | 0 | 189 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 0 | 27 | 83 | 0 | 0 | 9 | 12 | 1 | 5 | 317 | 0 | 461 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 1 | 15 | 494 | 38 | 2 | 37 | 196 | 132 | 2 | 2328 | 69 | 3316 |
| **all** | 452 | 37 | 1 | 1 | 71 | 640 | 38 | 2 | 75 | 217 | 139 | 13 | 3247 | 71 | 5004 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 570 | 11 | 0 | 48 | 0 | 135 | 764 |
| other | 3 | 12 | 3 | 85 | 0 | 736 | 839 |
| boundary | 460 | 166 | 2 | 328 | 0 | 2369 | 3325 |
| unknown | 0 | 0 | 0 | 0 | 0 | 76 | 76 |

Provable with Verus and not proven: 194.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 412 | 33 | 0 | 0 | 26 | 55 | 0 | 0 | 27 | 1 | 2 | 6 | 443 | 2 | 1007 |
| partly | 5 | 1 | 0 | 0 | 2 | 9 | 0 | 0 | 2 | 8 | 4 | 0 | 161 | 0 | 192 |
| model only | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 5 |
| external_body trusted | 6 | 1 | 0 | 0 | 27 | 83 | 0 | 0 | 9 | 12 | 1 | 5 | 310 | 0 | 454 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 1 | 21 | 503 | 38 | 2 | 37 | 196 | 132 | 2 | 2443 | 69 | 3445 |
| **all** | 423 | 37 | 1 | 1 | 77 | 650 | 38 | 2 | 75 | 217 | 139 | 13 | 3359 | 71 | 5103 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 541 | 11 | 0 | 48 | 0 | 123 | 723 |
| other | 3 | 13 | 3 | 85 | 0 | 752 | 856 |
| boundary | 463 | 168 | 2 | 321 | 0 | 2494 | 3448 |
| unknown | 0 | 0 | 0 | 0 | 0 | 76 | 76 |

Provable with Verus and not proven: 182.

## Quality of the ledger

Classes of shipped unsafe code: 1722 by machine (71 of them unknown), 3616 by reading, 50 after an attempted proof.

No safety condition is written: unsafe-block 969, unsafe-extern 177, unsafe-fn 383, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1582, function type 56, unsafe-block 3446, unsafe-extern 179, unsafe-fn 1761, unsafe-impl 10; 7034 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1293 | 0 | 0 | 0 | 0 | 0 | 1293 | 804 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 48 |
| pbt | 408 | 0 | 0 | 0 | 0 | 123 | 531 | 930 |
