# 0194: Check exact pthread attribute word updates

**2027-01-01 · Adopted**

The direct ctype-locator trial stopped at unsupported raw static borrows,
`as_ptr`, and `wrapping_add`. The existing const table proofs remain;
neither safety nor result is promoted for those three entries. Extending
the shared `update_word` image instead closes five missing x86-64 results
from a single checked body.

Pinned musl 1.2.6 admits mutex kinds 0–2, sharing 0–1, and nonnegative
condition clocks except 2 and 3. It returns EINVAL with no write on
rejection. The executing packer and the C entries now agree on the exact
word after success, not just on the value read back from the selected
field. The first verifier trial did not derive the zero-shift and full-mask
identities. Use a no-shift case in the shared specification, prove the full
mask case in the encoder, and spell the entry masks consistently with the
verified bit image. The barrier replaces the word; the others preserve its unrelated
bits. I1 supplies a live, initialized, exclusive native word. These five
do not use the capability probes of the robust/protocol setters.

Flip the live result word in the shared store and perturb every live C
operand. Require failure at the stated postcondition rather than a
precondition or parser failure. Keep the existing packer control and
compare the native attribute fixture and all importer objects.
