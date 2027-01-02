# Try a bounded copy for locale name fields

**2027-01-02 · Trial in progress**

After packing iconv aliases, `locale` entered the ten largest gaps.
X86-64 attribution 53345319211 finds 1,095 text bytes in
`locale_map::field`. It copies at most 23 bytes into a zeroed 24-byte
field using two iterators. Try a copy of two equal prefixes with the
same bound, retaining every byte and the final NUL.

Measure the linked root, not the local body alone: a variable-sized
copy can pull in the full public `memcpy` closure. Keep locale lookup,
publication, the caller's ownership contract and the allocator unchanged.
Check native setlocale behavior and name bounds before paired timing.
No new trust or public ABI change is intended.

X86-64 trial 53347357227 removed the large local body but retained the
2,041-byte `memcpy`; the default and alternate links grew by 1,128 and
1,127 file-backed bytes. Test two fixed-size endpoint windows instead:
for a length in `[width, 2*width)` they cover the complete name and
write identical bytes where they overlap. Keep the zeroed suffix.

X86-64 attribution 53348289401 saves 600 B per layout and retains no
`memcpy` body. All 3,314 proof verdicts and premises are unchanged;
six explanations differ. Add native pairs for C, a maximum-length
name, a mixed category list and the matching query. Run the existing
static and owned interpreter locale differential, including allocation
failure and mapped file cleanup, before timing.
