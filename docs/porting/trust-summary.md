# Trusted code: counts

Made by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. A row is one place in the source, however many units include its file.

## Rows by target

`common` is compiled for both; the denominator of a target is its own rows and the common ones.

| shipped code, kind | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| asm | 2 | 64 | 278 | 66 | 280 |
| external-body | 135 | 14 | 13 | 149 | 148 |
| external-spec | 1 | 0 | 0 | 1 | 1 |
| ghost-assume-new | 91 | 2 | 0 | 93 | 91 |
| global-asm | 123 | 32 | 71 | 155 | 194 |
| naked-asm | 0 | 1 | 0 | 1 | 0 |
| no-decreases | 13 | 0 | 0 | 13 | 13 |
| tracked-assume-new | 34 | 0 | 0 | 34 | 34 |
| unchecked-attribute | 101 | 0 | 0 | 101 | 101 |
| unsafe-block | 3101 | 362 | 688 | 3463 | 3789 |
| unsafe-extern | 169 | 18 | 14 | 187 | 183 |
| unsafe-fn | 1301 | 201 | 161 | 1502 | 1462 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 5080 | 694 | 1225 | 5774 | 6305 |

| unsafe keyword only | common | only aarch64 | only x86_64 | aarch64 | x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unsafe-block | 3101 | 362 | 688 | 3463 | 3789 |
| unsafe-extern | 169 | 18 | 14 | 187 | 183 |
| unsafe-fn | 1301 | 201 | 161 | 1502 | 1462 |
| unsafe-impl | 9 | 0 | 0 | 9 | 9 |
| **all** | 4580 | 581 | 863 | 5161 | 5443 |

Not in a shipped object: test, unsafe-block: 8; unbuilt, unsafe-block: 1; unbuilt, unsafe-fn: 1.

## aarch64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 559 | 560 |
| partly | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 52 | 120 | 172 |
| model only | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 2 |
| external_body trusted | 0 | 0 | 0 | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 8 | 197 | 207 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 11 | 8 | 1 | 1 | 96 | 37 | 1 | 3 | 46 | 2 | 1406 | 2608 | 4220 |
| **all** | 11 | 8 | 1 | 1 | 99 | 37 | 1 | 3 | 46 | 2 | 1468 | 3484 | 5161 |

## x86_64: unsafe blocks, functions, implementations and extern blocks

| Verus | A | A+B | A+B+C1 | A+C1+D | A+D | B | B+C1 | B+D | C1 | C1+D | D | unknown | all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| body proven | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 700 | 701 |
| partly | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 52 | 158 | 210 |
| model only | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 2 |
| external_body trusted | 0 | 0 | 0 | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 9 | 197 | 208 |
| assumption trusted | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unverified | 13 | 8 | 1 | 1 | 96 | 37 | 1 | 3 | 66 | 2 | 1520 | 2574 | 4322 |
| **all** | 13 | 8 | 1 | 1 | 99 | 37 | 1 | 3 | 66 | 2 | 1583 | 3629 | 5443 |

## Quality of the ledger

Classes of shipped unsafe code: 5922 by machine (4054 of them unknown), 102 by reading, 0 after an attempted proof.

No safety condition is written: unsafe-block 2094, unsafe-extern 201, unsafe-fn 598, unsafe-impl 7.

Every `unsafe` keyword in `crates/`: attribute 1570, function type 57, unsafe-block 4160, unsafe-extern 201, unsafe-fn 1664, unsafe-impl 9; 7661 in all.

Rust files in no unit: none.

Assembly files: 66. 61 are included by a `global_asm!` row. These are assembled alone and have no row: `crates/velc-ldso/src/Scrt1_aarch64.S`, `crates/velc-loader/src/Scrt1.S`, `crates/velc-loader/src/entry.S`, `crates/velc-rt/src/crt1.S`, `crates/velc-rt/src/crt1_aarch64.S`.
