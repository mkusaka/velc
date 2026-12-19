Native AVL tsearch/tfind/tdelete/twalk/tdestroy for the Linux LP64 profile.
Comparator and visitor callbacks are ordinary C calls. The key is the
first word of each node; insertion failure leaves the prior tree intact.
Traversal uses the public VISIT values, predecessor substitution and
postorder reclamation. Musl's observable rotation and callback order are
preserved on the tested valid trees. The algorithm follows musl's MIT
licensed AVL implementation (LICENSE-MIT and UPSTREAM-SHA256).

Six Verus checks cover comparator direction, depth limits, height updates
and that the chosen single or double rotation produces balanced replacement
heights given valid child heights. A const Fibonacci bound shows that 96
AVL levels cannot fit in an LP64 address space. These are not whole-tree
pointer/lifetime proofs: structural ordering and rotations' physical
pointer writes, C allocation, callbacks and reclamation remain trust gaps.
Public tests include all six-key permutations with 0..6 deletions, long
sorted/reverse/shuffled trees, exact visitation depth/order and callback
identity, duplicate lookup, native malloc failure and recovery.
