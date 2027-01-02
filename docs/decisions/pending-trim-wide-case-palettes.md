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

The first x86-64 proof (53280713485) stopped in the existing chunk
certificate because the evaluator did not reduce `spec_slice_len`.
Use the sequence view's length in the new index check. The first x86-64
size (53280720595) and regex pair (53280799397) finished successfully;
read their output before inferring the size or timing deltas. All 3,314
source-map rows were identical before the proof-only length fix.
The length fix reached SMT; x86-64 verify 53281540783 hit the default
budget in `row_before` and `packed_certificate`. Hide the index
predicate except in the table computation and decoder, and state
intermediate order and partition facts locally. No limits or contracts
are weakened. The focused unpack controls passed in 53281553049 and
53282463244, but the isolated proof (53282457632) still exceeded budgets
and missed result facts. Instead model the missing tails as implicit
zeros in both the decoder and the spec, retaining the same chunk
validity checks, including the live indices. The two 256-entry arrays
reconstructed byte-for-byte from the shorter arrays and implicit zeros.
X86-64 verify 53284211513 reached the default limit only in the final
certificate assembly. Check row validity and interval partition in
separate lemmas, then require both to establish the same certificate.
The implicit-zero unpack controls passed in 53284222341.
