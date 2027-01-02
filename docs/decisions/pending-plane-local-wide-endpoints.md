# Try plane-local endpoints for the wide-character table

**2027-01-02 · Trial in progress**

Every Unicode plane already ends at an interval boundary in the pinned
musl oracle. Keep the same 3,179 rows. Store their low 16-bit endpoints,
one byte per property selector, and 18 plane offsets, instead of 3,179
32-bit endpoint words in running code. This projects 3,143 fewer value
bytes before linking. The original words remain a proof and const-check
reference, not a second intended runtime table.

Scope the two-bound search to the input plane. Return the original full
row and read the palette only on a hit. Keep public contracts, alias
behavior, range and invalid descriptor handling. Const and Verus checks
relate compact endpoints and selectors to the original words. Retain
the partition, wrong interval, wrong selector and swapped case controls;
add a wrong plane base. All 1,114,112 points mapped to the exact original
row in the host model, and a wrong start failed at U+10000. This model is
not evidence about executing code. Check both native layouts for actual
savings and paired classification, case, fnmatch and regex timings.

The first x86-64 verification job (53289441994) stopped before proof
because the old `Properties` alias was unused after erasure. Inline
its tuple in the two specifications that still use it.
