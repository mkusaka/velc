# 0133: Outline the x86-64 subnormal decimal guard

**2027-01-01 · Adopted**

**Decision.** Keep the outlined guard. It removes the compatibility
workspace from the ordinary binary32/64 conversion frame without
changing which inputs need the guard. In particular, the negative
nearest-rounding equality exception must stay. No ABI, contract, trust
assumption, allocator, scanner window or direct decimal shortcut changes.

**Compared with step 111 (`801f0ce7`).** The native static `fscanf` and
`sscanf` links lose 144 text bytes each in both tested layouts. `strtod.o`
loses 160 bytes, while `scan.o` is byte-identical. The native AArch64
`strtod.o`, `scan.o` and all four measured ELFs are byte-identical.
The required `%d`, `%ld`, `%lf`, and short/long `strtod` timings show no
regression that separates from the paired A/A spread. Secondary timings
vary with layout: short decimal `strtold` is 1.018 times base in the first
layout and 0.971 times in the alternate layout. This does not close the
remaining x86-64 scanner gap (68,956/63,172 bytes vs 24,850/25,360 for musl).

**Rejected trial.** Outlining `reference80_cells` (`cf57ffa6`) was
intended to share the quotient and tail. The shipped default has only
one live caller. This grew both scanner links by 25 bytes, and `%Lf`
and short decimal `strtold` were 1.064 and 1.057 times base. The outline
is not retained.

**Checks.** The compiled guard agrees with musl on the exact negative
equality boundary (`strtof` gives `0x80000001`). A build with the equality
exclusion removed gives `0x00000000` on that same input. The existing
[portable edge generator](../../tests/strtod/edges.py) covers that input.
The check exercises the shipped x86-64 entry and a controlled wrong
build; it is not a new proof of the complete converter or its x87 policy.
Native Verus checks and Rust object comparisons passed on both targets.

**Evidence.** Actions 53089094492/53089106815 (baseline links),
53089637289 (rejected outline), 53089699728/53090057437/53090085433
(native pairs), 53090065994/53090073619 (verification), and 53090359583
(exact boundary and wrong version).
