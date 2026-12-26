The executable qsort/bsearch record materializer uses the pinned Verus
with_addr specification to carry the input allocation provenance and the
exact byte offset i*width. For a nonwrapping admitted caller window, the
resulting records remain in bounds and distinct qsort records are disjoint.
Actual qsort swaps use these certified window addresses and the rights to
the bytes behind them; the raw word transfer is trusted to exchange exactly
these bytes. Both comparison dispatches prove the actual passed record pointer
agrees with its index before the trusted C callback is invoked, and the ranks
are those of the bytes that are there. bsearch also relates the returned pointer
to the selected zero side and materialized record. The caller must still
supply real live storage. An order of the comparator is a condition of the
sorted result only, not of the bounds or the permutation.

The old windows external body is removed. The remaining raw callback
contracts no longer compute the selected element address; no new memory or
pointer axiom is added. Verified and ordinary code erase these relations.
The portable verifier-only gate changes a real swap operand, a comparison
input and a bsearch result while retaining in-range pointer computation; it
requires an actual proof diagnostic and no emitted object for all three.
