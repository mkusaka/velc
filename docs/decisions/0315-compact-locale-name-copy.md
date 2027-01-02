# 0315: Copy locale name fields with fixed endpoint windows

**2027-01-02 · Adopted**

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

X86-64 pair 53349372164 confirms −600 B in both layouts and 91/91
matching locale runs (100,395 lines); the allocation control kept the
file mapped. All 16 joint timing rows pass. Two alternate mixed query
rows miss only the ns cap (+4.04%/+9.476 ns and +2.51%/+5.900 ns).
Verify 53348727564/53348747524 and assembly 53348737860/53348756475
passed on x86-64/AArch64.

Arm pair 53349719209 saves 412 B per layout (380 text, 32 unwind).
All 91 native runs match (100,395 lines), with file retention and
allocation failure checks. All 16 timing rows pass the joint gate;
only the two alternate mixed query rows miss the ns cap (+0.96%/
+1.927 ns and +0.57%/+1.132 ns). No writable data or BSS size change.

Wrong-length control 53349764098 copied a 23-byte valid name as 22
bytes; the pinned-musl differential caught the truncated result.
The adopted tree preserves the tested runtime and harness. No new
trust, public ABI change, or independent full landing CI claim.
