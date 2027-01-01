# Check the stores at the l64a entry

**2027-01-01 · Trial**

The C entry proves that the store loop visits the encoded prefix through
the terminator and uses valid references to the existing seven-byte buffer.
The ghost sequence models the loop operands, not an atomic memory history.
The proof does not establish publication to another thread, the lifetime
of a saved result across another call, or the contents a concurrent reader
sees. The C caller must still serialize access or copy the result.
The loop adds no trust. H6 isolates the projection of the returned
address; the C precondition is unchanged.

Skipping the terminator must fail the prefix assertion. The C callers in
`tests/printable-long/fixture.c` and `tests/aarch64/gaps/texts.c` call `l64a`.
The object baseline is `61089ff16b9764250eea4076cffe87aa2a27e7c2b64165086bd10d150e3e469a`.

The x86-64 object pair (53132249432) refused the first version's indexed
`while` loop: it changed the emitted code. The proof now uses the original
zipped iterator and models its bounded prefix. The paired Arm and x86-64
objects then matched `intparse.o` (53132930184, 53132943181), but both proofs
(53132923776, 53132936265) stopped at a non-Copy array fill and an implicit
borrow of its indexed cell. The next version used explicit initializers
and tried to obtain the base address without indexing. The proof trials
(53133526807, 53133531204) refused `ptr::from_ref`, which has no pinned
Verus specification. `slice::as_ptr` also lacks a specification in the
pinned verifier (53134050853, 53134056621). The inlined H6 body is only the
original projection from the first static cell, not the loop or a promise
about the published bytes. A null result must fail the C postcondition.
The first proof of the zipped loop (53134649807) did not establish a slice
extension assertion. The loop now relates each written byte directly to the
iterator's indexed pair, as in the pinned iterator proof examples.
