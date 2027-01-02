# Try sharing the ASCII half of legacy iconv pages

**2027-01-02 · Trial in progress**

[Variable-length suffixes](pending-trim-iconv-identity-prefixes.md) saved
7,840 bytes on x86-64 but lost speed. Omit only the fixed ASCII half on
the 29 pages that preserve it. Keep IBM1047's full table and full reverse
search; it does not preserve ASCII. Use the high bit to select the fixed
half, rather than loading a length and checking a variable index.

All 7,680 entries reconstruct from generated musl 1.2.6 values, with
aliases and other tables unchanged. This removes 7,424 bytes of values
before link. Preserve identity preference, earliest matching output
byte, and replacement. Reuse the all-page differential, paired timings,
and the wrong boundary probe. No new trusted body is intended.

The first x86-64 pair (53267132146) passed behavior before failing timing.
Both links saved 7,104 file-backed bytes. Sixteen of 28 rows lost both
limits: ASCII up to +24.59%/+7.464 ns, mixed +21.17%/+4.607 ns, dense
+22.97%/+4.602 ns, and IBM1047 +16.85%/+2.942 ns. Reverse lookup and
replacement improved; the UTF-16 control passed. Picking the decoder
before the loop reduced losses to 9/28 and saved 6,896 B per layout
(53267775703), but the direct paths still failed the speed gate.

The next revision keeps the cursor state locally, as the fixed Unicode
path already does. It writes complete output units in the same order,
then publishes the four cursor slots on success or partial failure.
The active cursor slots remain distinct from each other and the data.
An overlap control checks that the next byte is not overwritten during
this direct conversion. The x86-64 pair 53268533927 saved 6,512 B in
both layouts and passed behavior. Dense two-byte output on the alternate
layout with an extra thread remained above both limits (+6.54%/+1.034 ns).

Try storing each complete one-, two-, or three-byte character as one
fixed-size unit. The checked capacity and overlap rule remain unchanged.
