# Verify the directory unit's scalar identity entries

**2027-01-01 · Adopted**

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
Verus object (53193879216). Moving them alone did not help (53195696922).
Define both specs at the public architecture module with the existing
`inline(always)` convention for shared spec functions. This removes the
stubs; no sections are filtered out of the comparison.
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

Native Verus/rustc object parity, the selector-proof refusal, 1,000
`identity_query` cases, and the wrong effective-UID result all passed on
x86-64 (53193883714) and AArch64 (53196907426). The whole-product native
rustc comparisons used step 124 `efb7e2f7`: all 112 AArch64 unit objects
and 13 packaged paths (53195700806), and all 222 paths per x86-64 default,
SSE2, AVX2 and direct profile (53193874847) matched. Assembly passed on
AArch64 in 53195700806 and on x86-64 with regenerated inventory in
53194315767. The final inline attributes are on erased specs only.
Plain Cargo and global negative controls passed (53193907379, 53193911977).

The proof map changes eight safety rows for four public names and no
result or termination verdicts. `getpgrp` still has an ordinary Rust entry.
