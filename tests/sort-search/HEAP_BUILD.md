# Allocation-free heap build: executable comparison budget

The actual heap builder's sift callbacks go through a checked wrapper
which calls the physical comparator once and increments an erased trace.
Each level has a parent-vs-child comparison and at most one sibling
selection. This includes a stopping comparison even when no swap occurs.
If a sift starting at i visits d levels in a heap with n records, the
occupied child at that depth proves `(i+1) * 2^d <= n`. For each level
k, among roots not yet built with indices below start, there are at most
`min(start, floor(n / 2^k))` that can reach that level. Summing those
credits over positive k gives at most n−1; a real decrement of start
spends at least d credits. The enclosing loop proves at most 2(n−1)
comparator calls during this heap-building phase, when it is reached.
This is distinct from the separately bounded Floyd extraction, insertion
and ordered-prefix repair. No worst-case time of caller callbacks or full
sort comparison ceiling follows from this property alone.

The native same-C-object record/key regression is the existing Floyd
fixture. The negative repeats the actual parent callback through its
charged adapter and must fail the real per-level budget before object
emission. The final compiler erases the proof; the default core from
Verus and ordinary Rust is byte-identical to the prior core at the
frozen flags. Rank consistency and comparator effects remain explicitly
trusted; the proof does not constrain arbitrary comparator code.
