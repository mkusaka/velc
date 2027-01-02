# 0255: Keep the current Arm AVL repair layout

**2027-01-02 · Trial not adopted**

The first Arm `tsearch` trial (53224323665) inlined balanced height repair
into insert and erase and outlined rotations. The exact survey layout
row moved from 144/143 to 141/140 ns against musl 120/120. Separate
edge/middle insertion, hit, miss and build controls did not identify a
larger gain; the focused assembly confirmed the calls were actually
moved. Linked text grew 120 bytes in the focused fixture and 4,204 bytes
in the wider survey fixture. On x86-64 the sampled functions and linked
sizes were unchanged.

A second trial (53251058243) used the recorded depth instead of the
child pointer to decide when insertion replay had reached the leaf.
The Arm target stayed near 143 ns against 120 ns; the larger signature
also failed the native lint, though the Arm proof completed. Refuse both
trials. The remaining cost needs a larger change such as a proved
bottom-up pointer route, not another adjustment to the recursive
layout. Comparator order, rotations and the node ABI remain as before.
