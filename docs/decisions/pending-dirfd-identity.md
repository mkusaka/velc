# Verify the directory unit's scalar identity entries

**2027-01-01 · Trial**

The four UID/GID entries check their selector and low-word projection,
without a C memory premise. On x86-64, only the identity-query use of the
existing raw syscall has a contract. On AArch64, check the existing
x86-to-native table for these selectors and call the existing `svc` leaf
with that number and six zero arguments. Other raw calls retain their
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

The proof control replaces the UID selector on the executing path with
another legal query. The raw precondition still holds, but the adapter
cannot relate the returned word to the requested operation. Native
checks compare the entries and hardware leaf with the independently
linked exports, and plant an unsupported operation in the effective
UID entry. The assembly checks separately validate the exact numbers
and argument registers, including the case where real UID and GID are equal.
