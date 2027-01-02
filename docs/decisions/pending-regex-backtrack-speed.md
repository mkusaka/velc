# pending: Shorten the step of the back reference matcher

**2027-01-03 · Adopted without inlining; inlining and one-record stack refused**

`regexec` with back references took about twice musl's time (CI run
53316393822). A sampling profile (run 53318434700) of
`\1\(a\{0,\}\)\{66\}` on five characters gave 1831 samples to velc and 784
to musl. No one place explains it: pushing and popping choices cost more
than in musl, every step looked the state up three times, and the tag
writer and `memcpy` were calls for rows of a few tags. Allocation,
clearing of the passed states and the turns of empty references did not
show.

The matcher now looks a state up once per step and copies tag rows one tag
at a time. No proof, unsafe operation or trust premise changes.
Runs 53330792195 (x86-64) and 53330802861 (AArch64), seconds,
musl / before / after:

| pattern, subject length | x86-64 | AArch64 |
| --- | --- | --- |
| `\1\(a\{0,\}\)\{66\}`, 5 | 1.05 / 2.20 / 1.90 | 1.02 / 2.28 / 2.18 |
| `\1\(a\{0,\}\)\{16\}`, 10 | 0.105 / 0.220 / 0.194 | 0.110 / 0.240 / 0.236 |
| `\1\(a*b*\)\{66\}`, 4 | 0.188 / 0.371 / 0.326 | 0.180 / 0.381 / 0.360 |

musl's time is not reached: about 1.8 times remains on x86-64 and 2.1 on
AArch64. `regex.o` text: x86-64 50290 to 50141 bytes, AArch64 38800 to 38948.
A pattern with eight groups and no match (16 characters) got slower here,
0.094 to 0.101 s on x86-64 and 0.103 to 0.107 s on AArch64; its rows are
longer. It is near 4 times musl, likely (not measured) because velc tries
every start, where musl can stop early and lose matches (M100).

**Refused: inlining the push and the tag writer.** x86-64, run 53323752576:
0.80 / 1.68 / 1.29 s on the first pattern, 8.50 / 17.61 / 13.57 s on six
characters, about 1.6 times musl. It adds 2042 bytes of text (50290 to
52332) to a root already larger than musl's, so it is not accepted. The tag
writer alone added 652 bytes for -12 to -19% (run 53321540321; see also
[0266](0266-share-arm-regex-tag-writes.md)). On AArch64 an inline push gave
10 to 13% (run 53326104385) but that paired run (53323781918, CPU part
0xd0c) failed: short back reference rows 4 to 9% slower and `repeated-tags`
alternate 7.5% slower, a row outside this matcher; cause not settled.

**Refused: one record for each choice.** One growing vector held the tags
and five words, so a pop had one check and one length update. Pushing the
tags one by one or by `extend` was 7 to 14% slower than the adopted code on
x86-64 on the table's patterns; on AArch64 it was 1 to 6% slower (runs
above). Text was within 64 bytes of the adopted code.

Checks of the final code (f42f7f97): Verus on both CPUs (run 53330156842);
paired rows and corpus replay on x86-64 (53330142302) and AArch64
(53330149487, CPU part 0xd49; no run on 0xd0c). All rows pass;
`backref-miss` on AArch64 is 2 to 4% slower.
