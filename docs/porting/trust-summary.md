# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 5 | 65 | 277 | 70 | 282 |
| assume-specification | 3 | 0 | 0 | 3 | 3 |
| external-body | 496 | 20 | 12 | 516 | 508 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 86 | 0 | 0 | 86 | 86 |
| global-asm | 132 | 23 | 71 | 155 | 203 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 44 | 0 | 0 | 44 | 44 |
| tracked-assume-new | 201 | 0 | 1 | 201 | 202 |
| unchecked-attribute | 149 | 0 | 0 | 149 | 149 |
| unsafe-block | 2967 | 191 | 299 | 3158 | 3266 |
| unsafe-extern | 159 | 11 | 6 | 170 | 165 |
| unsafe-fn | 1603 | 108 | 70 | 1711 | 1673 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5856 | 419 | 736 | 6275 | 6592 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2967 | 191 | 299 | 3158 | 3266 |
| unsafe-extern | 159 | 11 | 6 | 170 | 165 |
| unsafe-fn | 1603 | 108 | 70 | 1711 | 1673 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4739 | 310 | 375 | 5049 | 5114 |

Not in a shipped object: ghost, external-body: 7; ghost, external-spec: 1; test, unsafe-block: 8.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 412 | 33 | 0 | 0 | 26 | 53 | 0 | 0 | 28 | 1 | 2 | 6 | 368 | 0 | 929 |
| partly | 5 | 1 | 0 | 0 | 2 | 8 | 0 | 0 | 2 | 0 | 2 | 0 | 144 | 0 | 164 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 81 | 0 | 0 | 9 | 10 | 1 | 5 | 321 | 0 | 460 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 1 | 0 | 1 | 1 | 20 | 486 | 38 | 2 | 37 | 195 | 133 | 2 | 2496 | 78 | 3490 |
| **all** | 424 | 37 | 1 | 1 | 75 | 629 | 38 | 2 | 76 | 206 | 138 | 13 | 3331 | 78 | 5049 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 537 | 11 | 0 | 47 | 0 | 138 | 733 |
| other | 3 | 4 | 4 | 81 | 0 | 723 | 815 |
| boundary | 389 | 149 | 2 | 332 | 0 | 2544 | 3416 |
| unknown | 0 | 0 | 0 | 0 | 0 | 85 | 85 |

Provable with Verus and not proven: 196.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+D | A+C1+D | A+D | B | B+C1 | B+C1+D | B+D | C1 | C1+D | C2 | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 360 | 33 | 0 | 0 | 26 | 53 | 0 | 0 | 28 | 1 | 2 | 6 | 370 | 0 | 879 |
| partly | 5 | 1 | 0 | 0 | 2 | 9 | 0 | 0 | 2 | 0 | 2 | 0 | 146 | 0 | 167 |
| model only | 0 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 6 |
| external_body trusted | 6 | 1 | 0 | 0 | 26 | 81 | 0 | 0 | 9 | 10 | 1 | 5 | 308 | 0 | 447 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 0 | 0 | 1 | 1 | 26 | 495 | 38 | 2 | 37 | 195 | 133 | 2 | 2607 | 78 | 3615 |
| **all** | 371 | 37 | 1 | 1 | 81 | 639 | 38 | 2 | 76 | 206 | 138 | 13 | 3433 | 78 | 5114 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 484 | 11 | 0 | 47 | 0 | 126 | 668 |
| other | 3 | 5 | 4 | 81 | 0 | 739 | 832 |
| boundary | 392 | 151 | 2 | 319 | 0 | 2665 | 3529 |
| unknown | 0 | 0 | 0 | 0 | 0 | 85 | 85 |

Provable with Verus and not proven: 184.

## Quality of the ledger

Classes of shipped unsafe code: 1811 by machine (78 of them unknown), 3562 by reading, 51 after an attempted proof.

No safety condition is written: unsafe-block 978, unsafe-extern 174, unsafe-fn 390, unsafe-impl 3.

Every `unsafe` keyword in `crates/`: attribute 1551, function type 56, unsafe-block 3465, unsafe-extern 176, unsafe-fn 1781, unsafe-impl 10; 7039 in all.

Rust files in no unit: none.

Assembly files: 67. 63 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-boot/src/Scrt1_aarch64.S`, `crates/velc-boot/src/Scrt1_x86_64.S`, `crates/velc-boot/src/crt1.S`, `crates/velc-boot/src/crt1_aarch64.S`.

## Checks at run time

Functions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. A function with several results counts under each.

| tool | ok | found | survived | equal | undecided | not-executable | functions | shipped rows in functions that ran |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fuzz | 1295 | 0 | 0 | 0 | 0 | 0 | 1295 | 801 |
| mutation | 16 | 0 | 57 | 0 | 0 | 0 | 73 | 48 |
| pbt | 408 | 0 | 0 | 0 | 0 | 123 | 531 | 928 |
