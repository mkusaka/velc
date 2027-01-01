# 0156: Verify the errno address from the installed thread record

**2027-01-01 · Adopted**

The remaining `errno_pointer` proof starts at the installed TLS record, not
at a fresh permission from C. Keep the original thread pointer reads and
prove the address calculation, including provenance and the byte-52
field. AArch64 also proves the subtraction from TPIDR_EL0 to the start of
the record. The shared `ERRNO_OFFSET` is tied at compile time to
`offset_of!(Thread, errno)` on both targets, independently of the ABI
assertion for byte 52.

Trust only the register reads for this address projection: E14 supplies
the meaning of AArch64 TPIDR_EL0 and E13/E15 apply to the x86-64 FS:0 load.
The leaf relations, `errno_pointer` and the linked `__errno_location`
contract identify only the calling thread's field. They say nothing about
initialization, concurrent access or permission. The separate `Mine` and
raw store boundaries retain their memory premise (A9); an address proof
does not establish it. The wrong version changes only the address
operand to select the adjacent word, so no proof-only result can hide it.
The native contract check also compares the address with the actual TLS
record and checks separate threads and the C entry.

The first-ranked standalone gap, `Extent::element`, was not adopted. The
pinned verifier has no specification for the existing `ptr::add`
(53160924970). A verified `with_addr` calculation changed the x86-64 and
AArch64 objects (53161205720, 53161249254). Neither is proof credit for
shipped `Extent::element`, so that code was left unchanged.

The first errno AArch64 trial (53162159711) stopped before proof because
the record-size constant was outside `verus!`. The corrected trial proved
on AArch64 (53162395543); x86-64 verification and all core profile object
comparisons passed (53162155847).

With the shared offset definition, both native proofs (53164472189,
53164486370) accepted and refused the offset-only control (53164478756,
53164493208). Both native object pairs matched step 119 (`cace5e9a`), and
assembly checks passed (53164561195, 53164566653, 53166138711). Each CPU
passed 1,000 `own_errno_word` cases and noticed both native wrong versions
(53164575165, 53166138711). Plain Cargo and negative checks passed
(53164567008, 53164570743).

The proof map frees ten names on each CPU: `__errno_location`,
`fpathconf`, `pathconf`, `sem_init`, and the six wide integer conversions.
On Arm the four thread identity and cleanup rows gain partial credit for
the record projection alone. No complete result or termination verdict
changes, and the cleanup field accesses and callback remain unproved.

The step-120 review split the address predicate from the existing access
permission and checked the shared field offset independently. In-memory
comparison against `54353262` found no safety, result, or termination
category changes. Both CPUs passed native verification and object pairs
for core, threads and stdio (53179745233, 53179748805), and rejected changing
the shared offset to 48 at the `Thread` layout assertion (53179806106,
53180211107). The exact trusted-leaves bridges (53179741365) rejected both
wrong versions independently on each CPU. Native errno and stdio contracts
passed (53180211107, 53180215312).
