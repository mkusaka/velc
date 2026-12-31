# 0103: Gate inexpensive drift checks in the jobs that already build their inputs

**2026-12-31 · Adopted**

Run scalar locale, wide locale, legacy database and thread-equality ELF
identity checks in the existing assembly check, against the native archive
and interpreter DSO (default x86-64 profile). The x86-64 hosted leaf DSO
contains only the scalar locale coverage, so check that surface separately.
This tests whether the public names still select the exact audited definitions. A deliberately different body must
not match. On Arm also repeat the symbolic 16-byte mask checks with the
pinned Z3. The two wrong versions, a zero in place of the searched key and a
string stop that sees the terminator but not a mismatch, must fail. Neither kind of check assumes extra permissions at a C boundary.

Run the exact arithmetic companions and the direct cosh input model alongside
pinned Gappa in the existing AArch64 numbers job. The six public functions'
differential checks still run independently. The arithmetic checks refuse
understated analytic bounds or a dropped coefficient. The Gappa driver keeps
the rounded expression and must refuse a false claim about it: an error between
1 and 2 at one fixed input. Keep the package hash
and explicit verified executable path; missing tools must fail the check.
The reduced-domain bounds are not a proof of whole libm entries.

On the land-101 base, the Arm command in 52914390534 measured 2.686 s for
pinned Gappa (eight positive/negative pairs), 0.346 s and 5.390 s for the
analytic companions, 0.388 s for the mask checks and 1.064 s for all alias
checks, including their controls. The independent musl comparison matched
309,936 calls across the six entries and four rounding modes in 4.441 s.
The dispatch subsequently failed on two unrelated scratch witness copies;
the checked numerics and artifact controls had already passed. No new
runner or shipped dependency is needed. The historical dispatch 52918653021
repeated the controls and comparison at `8d421e96`, before the later route of
the Arm `log2` and its new Gappa source pin.
Its Gappa step took 2.374 s and the arithmetic companions 0.077 s and 5.118 s.
The full assembly work runs 52918265572 and 52918277081 instead stopped
before these gates at the inherited stale assembly-site inventory; it was
not regenerated or bypassed in the wrapper. Keep the large native Verus caller
suites, the cvc5 sweep, Alive2 and the disjoint bulk-copy cross-check on
demand; the full assembly job checks the overlapping copies. In run 52917003903 both native SDKs were rebuilt from the tested
candidate and its land-101 base in fresh output directories. Every regular
`.a`, `.o`, and `.so` in the default SDK matched by relative path and
SHA-256. These gates do not alter shipped sources or compiler flags.
