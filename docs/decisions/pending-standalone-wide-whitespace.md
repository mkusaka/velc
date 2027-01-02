# Keep the wide whitespace predicate independent of the packed table

**Trial.** `wcstod` calls `iswspace`, which retains the full x86-64
wide classification and case table (15,836 read-only bytes in the
LAND 126 survey). Implement the 21 whitespace points without a runtime
lookup. Keep the public call, locale forwards, weak aliases and exact
`class_answer(c, 10)` contract. Generic classification and case mapping
still use their existing table and proofs.

**Proof.** Extend the existing chunk certificate on the packed rows:
whitespace rows lie within a whitespace span; all other rows are
disjoint from every span. Separate row selection, table interpretation
and the interval-to-point argument. No table values, trust allowances
or solver budgets change. The wrong executable version substitutes
U+0084 for U+0085; its own result contract must refuse it.

**Trials not adopted.** Explicit conjunctions passed the x86 native
all-code-point matrix but failed Clippy's range lint (53219236578).
Using range patterns fixed the lint; a single projection proof exhausted
the default solver limit (53220036437). Keep the range patterns and split
that proof rather than raising the budget. The first Arm native harness
failed to link the reference's binary128 helpers (53219539406). The
first timing harness failed its own baseline wide floating fixture
(53219763443); it was not evidence of a regression. Use the compiler's
runtime archive and time the wide string scanner's whitespace route.

**Status.** The initial runtime shape saved 15,908/15,912 file-backed
bytes for x86 `wcstod` (53219539791). The revised proof and both-target
native, object/ABI, size and timing gates are not yet complete.
