# pending: Shorten the step of the back reference matcher

**2027-01-03 · Adopted**

`regexec` with back references took about twice musl's time (CI run
53316393822). A sampling profile (run 53318434700) of
`\1\(a\{0,\}\)\{66\}` on five characters gave 1831 samples to velc and 784
to musl. No one place explains it: pushing and popping choices cost more
than in musl, every step looked the state up three times, and the tag
writer and `memcpy` were calls for rows of a few tags. Allocation,
clearing of the passed states and the turns of empty references did not
show.

The matcher now looks a state up once per step, copies tag rows one tag at
a time, and inlines the push of a choice; on x86-64 the tag writer is
inline too, and both inlinings are limited to x86-64 (for the tag writer see
[0266](0266-share-arm-regex-tag-writes.md)). No proof, unsafe operation or
trust premise changes.

Native x86-64 run 53323752576, seconds, musl / before / after:

| pattern, subject length | musl | before | after |
| --- | --- | --- | --- |
| `\1\(a\{0,\}\)\{66\}`, 5 | 0.80 | 1.68 | 1.29 |
| `\1\(a\{0,\}\)\{66\}`, 6 | 8.50 | 17.61 | 13.57 |
| `\1\(a\{0,\}\)\{16\}`, 10 | 0.081 | 0.171 | 0.135 |
| `\1\(a*b*\)\{66\}`, 4 | 0.146 | 0.289 | 0.223 |

musl's time is not reached: about 1.6 times remains. musl's step is one
loop over a linked stack with pointers to the transitions; velc's has two
growable arrays and indices with checks, and no single change in trials
(runs 53319455264 to 53322589078) removed the rest. Layout moves these
timings by about 10%. Inlining costs size: x86-64 `regex.o` text 50290 to
52332 bytes.

On AArch64 an inline push gave 10 to 13% (run 53326104385) but that run of
the paired benchmark (53323781918, CPU part 0xd0c) failed: short back
reference rows 4 to 9% slower and `repeated-tags` alternate 7.5% slower, a
row that does not use this matcher, so the cause is not settled. With the
push out of line the gain is 2 to 6% (run 53327303665: 2.28 to 2.18 s on
the first pattern, musl 1.03 s) and `regex.o` text grows from 38800 to
38948 bytes.

Checks: the paired rows and corpus replay passed on x86-64 (run
53323771962) and AArch64 (runs 53327298084, on CPU part 0xd49, and
53328578959, both 0xd49; the final source has no run on 0xd0c). Verus passed on both (run 53328587003). Within the gate,
`backref-miss` is about 3% slower on both (x86-64 +3.1 ns, AArch64 +6 ns).

Size and speed on x86-64 (runs 53320510582, 53321540321), `regex.o` text
against the base: no inlining -149 bytes and -6 to -13%; inline tag writer
+652 bytes and -12 to -19%; both inline (adopted) +2042 bytes and -23%.

In the profile of the inlined matcher (run 53320510582) about a fifth of the
samples are the state lookup, a fifth the pop and half the transitions with
the push.

A pattern with eight groups and no match stays near 3.7 times. The likely
reason, not measured: velc tries every start, where musl can stop early and
lose matches (M100).
