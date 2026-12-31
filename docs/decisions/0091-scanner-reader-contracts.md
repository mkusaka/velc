# 0091: Independent contracts for more scanner paths

**2026-12-31 · Adopted**

Add a manual scope for three Prusti checks and one Aeneas/Lean check. The
routine checks are unchanged. No proof input or prover is a release input.

| Scope | Independent contract | Wrong version |
| --- | --- | --- |
| `decimal-small` | C11 `strtod` and musl `decfloat`: acceptance gives a maximal plain decimal run of one to eight bytes and its exact integer value, at most 2^24. An absent or nondecimal first byte is rejected. | Admit 2^24+1. |
| `scanf-set` | POSIX `fwscanf` and musl `vfwscanf`: save the optional inversion and first member position, and find the first eligible closing bracket before NUL. A bracket in the first member position is not a closer. | Close with a caret instead. |
| `catalogue` | musl `catgets`: a hit is a complete entry of the requested unsigned key at a multiple of 12 bytes from the supplied table start. This is a stride, not address alignment. The string helper finds the first NUL or proves none exists in the supplied suffix. | Compare with a different key; return the initial string cursor. |
| `tz-lean-number` | musl `getint`: consume the maximal ASCII decimal prefix and compute its residue modulo 2^32, before musl's signed conversion. Covers every slice and starting cursor. | Accumulate in radix 9. |

The source comparison checks exactly these executable items, after stripping
proof annotations:

- Decimal: `digit`, `observed`, `plain_end`, `small_decimal`.
- Wide scanf: `Set`, `Set::parse`, `Source::accept`. The slice-backed `Source`
  and its `peek`, `advance` and `again` operations are handwritten. They model
  a readable immutable wide string, not the `Text` pointer or its lifetime.
  Prusti checks the model operations; it assumes their correspondence to
  the shipped cursor, which the source comparison does not check.
- Catalogue: `room`, `word`, `records`, `bound`, `find`, `nul`.
- TZ: `digit`, `TEXT`, `number`. Lean evaluates a handwritten adapter for
  core's `RangeInclusive::contains` using the two comparisons and the exhausted
  range bound. The theorem uses only Lean's standard axioms; the adapter's
  correspondence to core is trusted, not checked by source comparison.

Prusti also trusts the handwritten `slice.get(usize)` spec in decimal and
catalogue and `Option::copied` in catalogue. The other predicates, invariants
and contracts are independent handwritten specifications, not copied bodies.
The scanf closer and catalogue no-terminator case go beyond Verus's contracts.
This does not prove arbitrary decimal token conversion, all scanf directives or
scanset matching, sorted-table lookup completeness, the C catalogue handle,
or the complete TZ grammar.

Refusals: Prusti did not establish the TZ digit predicate (52872838242),
not a musl counterexample. The full wide directive hit a Prusti ownership-wand
error (52873292696) and an Aeneas borrow translation error (52878411033).
An early scanset invariant failed (52881610557), and an early TZ Lean proof
failed its tactic check (52881445435). Neither was counted as proof evidence.

The four accepted checks took 64, 19, 84 and 144 s respectively in the
scanner-stage run (52882686774). Keep them manual or on scanner-stage
branches. Revisit the full reader contracts when the original scanner's
borrows and cursor refinement can be checked.
