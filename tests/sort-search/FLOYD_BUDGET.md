The actual Floyd extraction first moves to a leaf by promoting the larger
child, then repairs upward. A heap index i at depth d has
2^d <= i+1 < 2^(d+1). Each descent takes at most one sibling comparison,
and each possible ascent takes one comparison, including a final unsuccessful
attempt. The two observed callback counts therefore total at most twice the
actual descended depth. That depth has 2^d <= the live heap item count; on
x86-64 it is at most 63. The extraction loop charges these actual calls
against 126 times the number of completed extractions.

The claim is specifically for the Floyd extraction phase, not heap
construction or the monotonic/repair/insertion prepaths, comparator
instruction counts, or wall-clock time. It assumes the existing comparator
and raw caller-memory contracts. The proof counter erases, and does not change
the allocator, element swaps, ABI, or comparator invocation sequence.
