# 0296: Preserve queue order through insque and remque

**2027-01-02 · Adopted**

Keep the native splice, including `insque(item, NULL)` initializing a fresh singleton. Strengthen the executing C contracts: for any represented linear or circular queue, the exact node order after insertion or removal is the original sequence with one edit. This composes across calls without making the whole queue a precondition of either entry. The local frame still specifies the result with just the item and live neighbours. I1 and U3 attach those rights; no `restrict` or distinct-neighbour premise is added. A one-node ring can refer to itself, and an edit of a two-node ring can have one node as both neighbours. No synchronization is promised.

Compare against pinned musl in static and same-PIE modes, including uninitialized links for a new item, singleton and two-node rings, insertion after each possible position, exact payload/frame checks, and both link-direction wrong versions in the actual entry. Check the new sequence postconditions with wrong edit positions as well. The first scoped run (53308394396) verified all 58 search declarations on both CPUs but refused the differing Verus and rustc objects. Inlining the public spec items restored compiler identity. The second run (53309386042) also matched all runtime objects, refused all six wrong versions per CPU and passed the native frame; its Arm audit refused the inherited edition-2024 import order in the edition-2021 string core. Restore that import order and rerun without skipping the lint. This is a proof-only change; require byte-identical runtime objects and unchanged symbol ownership on both CPUs.

Adopted with run 53312331221: full Verus and six refused wrong versions per
CPU, 21 linear and circular edits equal to pinned musl in static and same-PIE
programs, and every compared object (100 on AArch64, 113 in each x86-64
profile) byte-identical to the base.
