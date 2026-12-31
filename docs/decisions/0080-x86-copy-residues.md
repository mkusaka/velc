# 0080: Check the x86-64 disjoint copy with word residues

**2026-12-31 · Adopted**

**Decision.** Use the pinned CI Z3 and the same integer-residue method as
record 0066. Decode the positive copy graph, with separate entry and
128-byte loop cutpoints for the emitted vector variants. Check contents
by following each loaded word to its store and covering an arbitrary
byte of the promised destination. This avoids a symbolic memory array.

**Evidence.** An exploratory run on one default DSO decoded 252
instructions and checked the entry, three loop steps, and three controls
in 4.25 seconds using Z3 5.5.0. The current fixtures include three emitted
shapes (2041, 2057, 1320 bytes). The matrix trial produced ten UNSAT
entry/loop queries and SAT for the wrong store offset, REP count, and
stride on each body. Archive and DSO checks now use the same public-entry
and dispatch-target binding as the x86-64 comparison check.

**Use and limits.** Run `bash tools/lab/run.sh x86_64 asm` against the
candidate; record wrapper time in addition to this check. This covers
stable disjoint ranges with an exclusive destination, non-wrapping
addresses, forward DF, and the dispatch/ABI premises. The full span has a
byte pin, but overlapping `memmove` paths are not proved. Revisit for a
changed byte shape, overlap coverage, or if the wrapper budget requires
sharing more proof queries across the vector variants.
