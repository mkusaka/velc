# Whole numerical mantissa alignment

> The callers named here are those of the time of writing. Since
> [record 0173](../../docs/decisions/0173-musl-floating-ring.md) default binary80
> text goes through the shared ring instead. The lemma about the shared integer
> operation is unchanged.

For a nonnegative shift s, the live limb loop proves that the value of
each processed input prefix times 2^s equals the written shifted prefix
plus its pending high carry at the next word's radix place. The widened
two-word split is exact arithmetic, and the two fragments ORed together
occupy disjoint bits. When the final carry is either written or zero,
the retained canonical output equals the whole input times 2^s.
The separately checked per-word clipping semantics remain in place.

The actual quotient path calls this alignment wrapper. For a canonical
nonzero input D in an N-word array, D times 2^s below 2^(64N) implies
the representation has room for every shifted active word and any
nonzero final spill. This bridge is proved, not an assumed equivalence.
The zero case and exact last-word boundary are covered. The wrapper
also has the directly witnessed non-clipping contract when a caller
knows the active extent and final spill.

The converter's existing computation of k from the two operand bit
lengths must still be proved to establish k<64, the capacity condition
and the first-step numerator bound. This is not an unconditional
whole-converter or rounding proof.

Shifting the initial quotient divisor one bit too little passed the
old 125/0 proof and changed 2400 of 5600 ordinary decimal rows.
The new actual alignment wrapper rejects it. Prior and candidate
produce identical decimal bytes; pinned decimal and hex (5600+17280)
and 16 KiB guarded binary80 pass with native static and same PIE.
