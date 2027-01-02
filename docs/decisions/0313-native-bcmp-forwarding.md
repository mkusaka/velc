# 0313: Check the emitted bcmp tail transfer

**2027-01-03 · Adopted**

Musl 1.2.6 `src/string/bcmp.c` returns `memcmp`'s exact result, not merely
an equal/unequal flag. The wrapper check accepts one tail transfer only,
with no argument or return-state change. It checks the archive relocation
and actual owned and hosted bindings to the independently checked
`memcmp`. No runtime entry or ownership changes are needed.

I15/V3 cover the comparison, including overlapping readable ranges and
observed byte representations. V16 covers the tail instruction and its
owned binding. This composes a result and termination proof, not a Rust
raw-pointer safety or application replacement proof.

Refuse a linked call instead of the tail, a wrong linked destination or
relocation, a duplicate archive index entry and a moved export. Test the
exact signed byte difference, equal inputs, shifted overlapping read-only
ranges and zero lengths in pinned static and same-PIE programs. Keep the
existing comparison checks, coverage anchors and runtime bytes.

Adopted with run 53345017146: full Verus, the emitted check with every refusal
above, and 40 guarded comparisons on each CPU; objects identical.
