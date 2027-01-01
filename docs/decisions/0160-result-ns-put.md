# 0160: State the byte effects of the DNS integer stores

**2027-01-01 · Adopted**

musl 1.2.6's `ns_put16` and `ns_put32` write the low 16 or 32 bits of
their C argument, highest octet first, with no alignment requirement.
The result contract names each byte of the final `PointsTo` value at the
original destination. The loan is exclusive for exactly two or four bytes.
It may start uninitialized. The existing `ptr_mut_write` consumes the
actual encoded array and establishes the new value; there is no parallel
ghost receipt or new trusted write. The code has no other write path.

Keep the native encoders and stores. Swapping octets in each real store
operand must fail the byte-level postcondition; the existing wrong-address
control checks the loan. `tests/wire/int-matrix.c` checks unaligned calls,
LP64 truncation, and surrounding canaries against the pinned C ABI.
Validate this theme with the combined result-A tip on both targets.
