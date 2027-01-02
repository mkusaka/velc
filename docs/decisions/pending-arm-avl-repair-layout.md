# Keep the current Arm AVL repair layout

The first Arm `tsearch` trial (53224323665) inlined balanced height repair
into insert and erase and outlined rotations. The exact survey layout
row moved from 144/143 to 141/140 ns against musl 120/120. Separate
edge/middle insertion, hit, miss and build controls did not identify a
larger gain; the focused assembly confirmed the calls were actually
moved. Linked text grew 120 bytes in the focused fixture and 4,204 bytes
in the wider survey fixture. On x86-64 the sampled functions and linked
sizes were unchanged.

Do not land the annotation change for a roughly 2% gain. The next trial
should isolate traversal or allocator work rather than repeat a layout
change. Rotations, comparator order and the node ABI remain as before.
