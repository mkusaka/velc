# Try computing address policy and scope together

**2027-01-02 · Adopted**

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

X86-64 pair 53308360554 confirmed 432 B savings per layout and passed
all 20 timing rows under the joint gate. Eight missed the individual
1 ns limit only, all within the same pair's A/A ratio band. Largest
relative loss was +2.65%/+3.254 ns for IPv6 canonical lookup; largest
absolute increase was +0.87%/+48.511 ns for the hosts lookup. Local
static (32 cases), owned numeric netdb, and 269 shipped corpus inputs
passed with the existing resolver-ID exclusion.

The fixed Arm pair 53309641929 saved 336/332 B in default/alternate
layouts (text −320/−324 B, read-only −16/−8 B). Data, unwind, BSS and
musl stayed unchanged. All 20 rows passed the joint gate; five individual
ns-only losses were within A/A. Largest relative loss was +2.59%/+5.391 ns
for IPv6 canonical lookup; largest absolute increase was +0.55%/+20.493 ns
for hosts lookup. The same local, owned PIE and corpus checks passed;
x86-64 netdb rerun 53309650331 passed after the fixture port.

Arm verify 53307519205, assembly x86-64/Arm 53307533718/53308553576,
and focused wrong versions 53307541525/53309027997 passed. Keep the
shared classification on both targets. This is scoped native work
evidence, not a claim of independent full landing CI.
