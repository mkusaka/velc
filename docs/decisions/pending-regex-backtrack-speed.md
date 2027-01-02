# pending: Shorten the step of the back reference matcher

**2027-01-03 · Adopted: one lookup per step; inlining, element-wise push and one-record stack refused**

`regexec` with back references took about twice musl's time (CI run
53316393822). A sampling profile (run 53318434700) of
`\1\(a\{0,\}\)\{66\}` on five characters gave 1831 samples to velc and 784
to musl. No one place explains it: pushing and popping choices cost more
than in musl, every step looked the state up three times, and the tag
writer and `memcpy` were calls for rows of a few tags.

The matcher now looks a state up fewer times. On x86-64 it does so once per
step and restores tags one at a time; on AArch64 it reuses the lookup only
for the transitions, which keeps the text size. The differences are cfg
blocks inside the functions. No proof, unsafe operation or trust premise
changes. The paired benchmark got the rows `backref-repeat` and
`backref-groups`, so that long searches are measured.

Runs 53334048313 (x86-64) and 53334056039 (AArch64), seconds,
musl / before / change:

| pattern, subject length | x86-64 | AArch64 |
| --- | --- | --- |
| `\1\(a\{0,\}\)\{66\}`, 5 | 1.02 / 2.15 / -7% | 1.02 / 2.28 / -3% |
| `\1\(a\{0,\}\)\{16\}`, 10 | 0.102 / 0.214 / -5% | 0.110 / 0.239 / -3% |
| `\1\(a*b*\)\{66\}`, 4 | 0.183 / 0.365 / -7% | 0.180 / 0.381 / -3% |
| eight groups, no match, 16 | 0.023 / 0.091 / -4% | 0.026 / 0.103 / -5% |

musl's time is not reached: about twice remains. With no match musl can
stop early and lose matches (M100); velc tries every start.

`regex.o` text: x86-64 50290 to 50092 bytes, AArch64 38800 unchanged. All
52 paired rows pass on both (53334076243, 53334082283; AArch64 CPU part
0xd49, no run on 0xd0c). Verus passed on both (53334088342).

**Refused, with numbers against the base of that time:**

- Inlining the push and the tag writer on x86-64 (run 53323752576): 1.68 to
  1.29 s on the first pattern (musl 0.80), 17.61 to 13.57 s on six
  characters. It adds 2042 bytes to a root already larger than musl's. The
  writer alone added 652 bytes for -12 to -19% (53321540321, see
  [0266](0266-share-arm-regex-tag-writes.md)). An inline push on AArch64
  gave 10 to 13% (53326104385) but its paired run (53323781918, 0xd0c)
  failed on short back reference rows and one row outside this matcher.
- Pushing and restoring tags one at a time on both: 12 to 14% on x86-64
  long patterns, but eight groups with no match got 8% slower there
  (53330792195); AArch64 grew 148 bytes for 1 to 6% (53330802861).
- One vector with the tags and five words for each choice: 7 to 14% slower
  than that form on x86-64, 1 to 6% on AArch64 (same runs).
- A bulk copy only above eight tags (53331667136, 53331675731): text +468
  bytes on x86-64 and +1292 on AArch64.
