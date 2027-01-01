# Verify the errno address from the installed thread record

**2027-01-01 · Trial**

The remaining `errno_pointer` proof starts at the installed TLS record, not
at a fresh permission from C. Keep the original thread pointer reads and
prove the address calculation, including provenance and the byte-52
field. AArch64 also proves the subtraction from TPIDR_EL0 to the start of
the record. The shared `ERRNO_OFFSET` is the same constant used in startup.
The returned address still does not lend permission to the caller.

Trust only the register reads for this address projection: E14 supplies
the meaning of AArch64 TPIDR_EL0 and E13/E15 apply to the x86-64 FS:0 load.
The existing errno write and the initialization and uniqueness of the actual
TLS cell are outside this proof. The wrong version changes only the address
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
comparisons passed (53162155847). Subsequent qualification checks the
shared offset definition, the full trust and contract rows, and both CPUs.
