# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 3 | 64 | 278 | 67 | 281 |
| external-body | 264 | 45 | 13 | 309 | 277 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 94 | 7 | 0 | 101 | 94 |
| global-asm | 123 | 32 | 71 | 155 | 194 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 33 | 1 | 0 | 34 | 33 |
| tracked-assume-new | 43 | 14 | 0 | 57 | 43 |
| unchecked-attribute | 115 | 0 | 0 | 115 | 115 |
| unsafe-block | 2990 | 398 | 688 | 3388 | 3678 |
| unsafe-extern | 170 | 19 | 14 | 189 | 184 |
| unsafe-fn | 1352 | 229 | 161 | 1581 | 1513 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 5198 | 810 | 1225 | 6008 | 6423 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 2990 | 398 | 688 | 3388 | 3678 |
| unsafe-extern | 170 | 19 | 14 | 189 | 184 |
| unsafe-fn | 1352 | 229 | 161 | 1581 | 1513 |
| unsafe-impl | 10 | 0 | 0 | 10 | 10 |
| **all** | 4522 | 646 | 863 | 5168 | 5385 |

Not in a shipped object: ghost, external-body: 3; test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 5 | 34 | 0 | 0 | 0 | 0 | 5 | 0 | 1 | 0 | 0 | 16 | 557 | 618 |
| partly | 0 | 1 | 0 | 0 | 0 | 6 | 0 | 0 | 2 | 0 | 0 | 165 | 131 | 305 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 5 | 6 | 0 | 0 | 0 | 24 | 53 | 0 | 0 | 2 | 0 | 104 | 178 | 372 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 10 | 0 | 1 | 1 | 1 | 46 | 355 | 3 | 2 | 56 | 2 | 1521 | 1868 | 3866 |
| **all** | 20 | 44 | 1 | 1 | 1 | 77 | 414 | 3 | 5 | 58 | 2 | 1808 | 2734 | 5168 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 602 | 2 | 0 | 89 | 0 | 337 | 1030 |
| other | 0 | 0 | 5 | 23 | 0 | 296 | 324 |
| boundary | 16 | 172 | 2 | 82 | 0 | 1309 | 1581 |
| unknown | 0 | 131 | 0 | 178 | 0 | 1924 | 2233 |

Provable with Verus and not proven: 428.

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+B+D | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 5 | 34 | 0 | 0 | 0 | 0 | 5 | 0 | 1 | 0 | 0 | 16 | 679 | 740 |
| partly | 0 | 1 | 0 | 0 | 0 | 6 | 31 | 0 | 2 | 0 | 0 | 137 | 131 | 308 |
| model only | 0 | 3 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 7 |
| external_body trusted | 5 | 4 | 0 | 0 | 0 | 23 | 49 | 0 | 0 | 2 | 0 | 98 | 152 | 333 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 14 | 8 | 1 | 1 | 1 | 49 | 459 | 3 | 3 | 67 | 2 | 1609 | 1780 | 3997 |
| **all** | 24 | 50 | 1 | 1 | 1 | 79 | 545 | 3 | 6 | 69 | 2 | 1862 | 2742 | 5385 |

Whether a proof is possible, against what is proven:

| provable | body proven | partly | model only | external_body trusted | assumption trusted | unverified | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| verus | 724 | 33 | 0 | 85 | 0 | 394 | 1236 |
| other | 0 | 0 | 5 | 20 | 0 | 368 | 393 |
| boundary | 16 | 144 | 2 | 76 | 0 | 1404 | 1642 |
| unknown | 0 | 131 | 0 | 152 | 0 | 1831 | 2114 |

Provable with Verus and not proven: 512.

## Quality of the ledger

Classes of shipped unsafe code: 5081 by machine (3005 of them unknown), 899 by reading, 51 after an attempted proof.

No safety condition is written: unsafe-block 1859, unsafe-extern 201, unsafe-fn 560, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1572, function type 58, unsafe-block 4085, unsafe-extern 203, unsafe-fn 1743, unsafe-impl 10; 7671 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
