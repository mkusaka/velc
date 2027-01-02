# 0246: Reject the wide case palette with a lower-bound-only search

**2027-01-02 · Trial, not adopted**

Replace the 256 mask/lower/upper triples with u16 masks, two byte-sized
indices and one i32 delta palette. Decode only on a hit, after a search
for the first upper endpoint at or above the code point. Recreate every
original record from the pinned generator; the certificate still checks
the full interval partition, masks, deltas and unchanged public results.

Earlier proof drafts exhausted the default budget in the certificate or
search. Separating the decoded model and the endpoint-only search verified
122 items on AArch64 without new budgets or assumptions, with identical
Verus/rustc objects. A swapped-delta mutant failed the `unpack`
postcondition; no mutant object was emitted. The standalone endpoint
search with the original table had no Arm object-size gain.

Native x86-64 run `53233481930` reduced both regex links by 992 bytes
(1,024 fewer read-only bytes, 32 more executable bytes). The UTF-8 class
match lost 8.1% and 8.588 ns in the default paired median; A/A's upper
quartile was 1.018. This crosses both limits. Keep the shipped table and
search. Revisit the encoding only with a match path that retains speed.
