# Verify the AArch64 wide-string zero-mask adapter

**2027-01-01 · Trial**

The ranked SSE2 key mask is shared by the typed string loan and the
separate byte-range memory model. Leave that bridge for a shared witness
rather than add a second machine body or an unverifiable loan. This slice
uses the existing wide-string extent to prove `zero_marks` passes the
actual aligned, page-local operand with its provenance. V3 describes only
the word lanes in the view; I16 supplies the same load boundary as before.
`zero_words` keeps the exact LDR/CMEQ/XTN/FMOV instruction template.

The first trial proved the clean Arm unit and emitted the same Verus and
rustc objects (53201322002). Its mutant tried to execute a ghost pointer,
which is a compile failure, not a refusal. Perturb the actual executable
load address instead. The native control replaces the zero test with a
greater-than-zero test; it must fail the visible-lane comparison. The
first whole-product run (53202246853) stopped at compilation of a unit
outside the core. The shared block module is also mounted by stdio, which
has no core `Extent`; keep the extent in the string adapter and pass its
borrowed points-to map to the shared leaf. Its native product matched the
base, but separate quantifiers for the loan and leaf did not discharge the
proof obligations (53203938541). A shared predicate resolved the leaf's
precondition but left the bridge assertion unproved (53204947199). Match
the trigger of the bridge's quantified facts to the shared predicate's
map membership and cells, not just the values in the view.
