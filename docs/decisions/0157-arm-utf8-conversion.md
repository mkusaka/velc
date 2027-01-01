# 0157: Specialize the Arm bulk decoder by locale

**2027-01-01 · Adopted**

Measured step 119 against static musl 1.2.6 on pinned native Arm and x86-64.
`mbstowcs`, `mbsrtowcs`, and `mbsnrtowcs` share the bulk decoder; the reverse
`wcstombs` and `wcsrtombs` entries share the encoder, not the decoder. The
matrix covers 16, 64, 384, 4,096 and 16,384 characters, ASCII, homogeneous
2-, 3- and 4-byte text, mixes with and without ASCII, ASCII runs, and bad
leads or continuations, with both count and write calls. Each result is
checked before measurement.

The Arm decoder selects the locale before its inner loop and keeps its
16-byte ASCII widening path. Skip that block probe when the second byte
is non-ASCII. Validate both UTF-8 continuation bytes of a three-byte
character together. Keep the range and surrogate checks, and reuse the
checked four-byte helper instead of a scalar pending-state loop. Fall back
to the existing stateful decoder at the first unconsumed byte; no new raw
load or trust. Existing C extent and same-page vector load assumptions
still apply. The Arm wrong version accepts a bad final continuation byte.

| Arm `mbstowcs`, 384 characters | Before (ns) | After (ns) | Musl (ns) |
|---|---:|---:|---:|
| ASCII, write | 115 | 99 | 151 |
| ASCII + 2 + 3, write | 1,690 | 1,218 | 1,151 |
| ASCII + 2 + 3 + 4, write | 2,065 | 1,436 | 1,323 |
| 4-byte, write | 3,145 | 2,100 | 1,442 |
| ASCII + 2 + 3 + 4, count | 1,964 | 1,276 | 1,288 |

Run 53166835793: no Arm inbound row regressed beyond both 5% and 1 ns
against step 119. The target mixed write recovered 472 ns but still trails
musl by 67 ns. Homogeneous non-ASCII and several other mixes still trail.
The Arm isolated `mbstowcs` text grew 472 B; the x86-64 isolated text size
was unchanged. The reverse encoder was not changed.

Refused trials: the isolated ASCII lookahead improved alternating mixes
but regressed other inputs (53163871413); a shared out-of-line pass regressed
short controls and x86-64 counts (53164490157); retaining an inline Arm
pass without separating locales and pairing continuation checks still
regressed two-byte counts and three-byte conversions (53166331565).
