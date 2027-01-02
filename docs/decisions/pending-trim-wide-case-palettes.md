# Try dropping unused wide-character palette entries

**2027-01-02 · Trial in progress**

The regex link retains the shared 14,764-byte wide-character table.
Its 3,179 endpoints select only 187 property triples and 170 case
deltas. Drop the unused zero tails, removing 620 value bytes before
linking. Keep the two-bound search and exact interval words; the
[lower-bound trial](0246-pack-wide-case-lower-bound.md) changed that
search and lost class-match speed.

The const build checks and Verus chunk certificate cover every
endpoint and both live delta indices. The lookup uses checked,
nonpanicking reads. Keep the existing wrong slot, endpoint and case
order controls. Reconstructing all 1,114,112 code points from the
prior table reproduced the pinned oracle SHA-256 before regenerating
its two shorter palettes. Run the native oracle and check both
layouts for file-backed savings and lookup/matching speed before
adopting. No additional trust is proposed.
