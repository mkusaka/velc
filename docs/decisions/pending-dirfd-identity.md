# Verify the directory unit's scalar identity entries

**2027-01-01 · Trial**

The four UID/GID entries check their selector and low-word projection,
without a C memory premise. On x86-64, only the identity-query use of the
existing raw syscall has a contract. On AArch64, generate the five identity
rows from the same musl tables as the general map, prove the identity
projection, and pass its result and six zero arguments to the existing
`svc` leaf. Other raw calls retain their
old routes and have no new proof. I35 is the kernel effect and reply
boundary, not a credential-value or completion guarantee.

The first native trials (53192249958, 53192253926) reached the known
unsupported `no_mangle` attribute inside the entry macro. The next trial
required the explicit linker-attribute inventory and left the AArch64
generic translation chain unverified. Use four explicit checked entries,
the existing linker-only attribute rule, and the verified AArch64 number
translation feeding the actual `svc` operand. Leave `getpgrp`'s outer
entry unchanged; it shares the checked adapter. The first AArch64 proof
build with ghost re-exports emitted two unexpected spec stubs in the
Verus object (53193879216). Define both specs at the public architecture
module instead; do not filter those sections out of the comparison.
A partial contract on the general translation table also gave unrelated
calls `partly` verdicts. Only the generated identity projection is now
checked; the general table and all its existing callers are unchanged.

The proof control replaces the UID selector on the executing path with
another legal query. The raw precondition still holds, but the adapter
cannot relate the returned word to the requested operation. Native
checks compare the entries and hardware leaf with the independently
linked exports, and plant an unsupported operation in the effective
UID entry. The assembly checks separately validate the exact numbers
and argument registers, including the case where real UID and GID are equal.
