# Try computing address policy and scope together

**2027-01-02 · Trial in progress**

The `getaddrinfo` address sort computes precedence and label, then
scope, for each destination and selected source. Those callers repeat
the leading-zero scan for loopback and mapped IPv4 classification.
Use one scan for each address and carry its loopback result into the
scope calculation. Keep the existing classification rules, source
selection, ordering key, and public mapped-address contract. Add no
trust or C ABI change.

A host model matched the original classification on 262,528 address
samples. Check the exact mapped-address and scope contracts with wrong
versions, and measure the linked change and paired native timing in
both layouts before adopting. The model is not an executing proof.

X86-64 attribution 53307260748 saves 432 text bytes in both
`getaddrinfo` layouts, with read-only, data, unwind, BSS and musl sizes
unchanged. `__velc_lookup_name` shrinks from 4,686 to 4,235 bytes and
`policy_of` grows from 220 to 234. The x86-64 proof (53307253161) passes;
all 3,314 source-map rows are unchanged. Time numeric, canonical hosts,
and dual-loopback lookups to cover the path that sorts two addresses.

The first Arm pair (53308546122) passed the 32 local cases, then the
owned-PIE fixture failed to compile its x86-64-only syscall stub. Use
the ARM socket syscall range and standard syscall entry there, matching
the existing local fixture. Keep the owned-provider assertions and
network-denial filter on both targets; the failure did not reach timing.
