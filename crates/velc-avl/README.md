Native AVL tsearch/tfind/tdelete/twalk/tdestroy for the Linux LP64 profile.
Comparator and visitor callbacks are ordinary C calls. The key is the
first word of each node; insertion failure leaves the prior tree intact.
Traversal uses the public VISIT values, predecessor substitution and
postorder reclamation. Musl's observable rotation and callback order are
preserved on the tested valid trees. The algorithm follows musl's MIT
licensed AVL implementation (LICENSE-MIT and UPSTREAM-SHA256).

Verus proves, for every tree that these functions made and every comparison:
each node is used by who owns it only and is freed once; the tree stays
balanced and has 91 levels at most; `tsearch` adds one node or none and
`tdelete` takes one key away, and the others keep their order. If the
comparison is an order, the keys stay sorted, a key is found if it is there,
and no key is there twice. The proof keeps a ghost tree with the right to each
node (`tree.rs`). Taken for granted: C allocation, that the root is as the last
call left it, and the functions of the program (`order.rs`). The order of the
calls of `twalk` is tested, not proved.
Public tests include all six-key permutations with 0..6 deletions, long
sorted/reverse/shuffled trees, exact visitation depth/order and callback
identity, duplicate lookup, native malloc failure and recovery.
