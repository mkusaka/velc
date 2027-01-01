# 0197: Credit the pinned string comparison, version and span results

**2027-01-01 · Adopted**

Pinned musl `strcmp` and `strncmp` return the unsigned-byte difference at
first mismatch or zero, or zero at the comparison bound. `strcoll` and
`__strcoll_l` use that bytewise ordering; the weak locale spelling is
checked at the ELF boundary. I14 specifies the two stable inputs up to the
first zero or bound. U3 erases both views and permissions. O2/O3 describe
one addressed scalar observation; vector paths also use I16 and V1/O4 on
Arm or V2 on x86-64. No locale-dependent collation is claimed.

`strverscmp` now forwards its existing C input loans to the checked
version comparator instead of manufacturing erased views. For pinned
musl, integral digit runs order by length before their differing byte;
leading-zero runs have their own byte-order rule. The result uses I14,
U3 and O2/O3, not a vector-mask or callback premise. Preserve the native
entry bytes. `strspn` returns the maximal accepted prefix; close only its
x86-64 result under I14, U3 and O2/O3, not the unchecked Arm vector path.

Perturb the live inputs, bounds or ordering mode; require result
postcondition failures. Check both ELF owners with a swapped weak alias,
all importer objects, and the pinned native comparison cases, including
zero bounds, guard-adjacent strings, high bytes and digit runs.
