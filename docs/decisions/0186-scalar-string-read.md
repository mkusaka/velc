# 0186: Verify the scalar address and permission before the volatile string read

**2027-01-01 · Adopted**

The length scanner uses the shared O2 in-bounds add and a single O3 volatile
byte read. Verus matches the computed address to the initialized permission
for that exact byte. The returned value comes from that read. The map's
existing borrowed extent is preserved; the two other callers pass on the
same C string range from `prefix` or `own_string`, without a new C premise.

Keep the volatile operation rather than substituting an ordinary load. The
Verus wrong version changes the actual pointer index and its matching loan
to zero, leaving the requested result at the original index. A separate
native wrong version corrupts the returned byte in the owning crate.

The initial x86-64 trial found a stdio import formatting issue (53177446353).
The initial Arm trial needed explicit permission-lookup triggers in
`scan_right` (53177450751). Neither is a wrong-version refusal. The corrected
native proofs and core/stdio object pairs matched the baseline on both CPUs
(53177960444, 53177965562).

This closes x86-64 `strspn` safety only. The aligned block masks used by other
scanner paths remain outside this group. No result or termination verdict is
promoted.

The real-index postcondition control was refused on both CPUs (53181537345,
53181542647). Each CPU passed 5,000 primitive and 20,000 scanner cases and
noticed the native wrong operation (53181652976, 53181648632). Native
assembly (53181548740, 53181648632), Cargo (53181657135), and global negative
checks (53181661584) passed. The checked-in coverage rows distinguish this
scalar path from the vector path.
