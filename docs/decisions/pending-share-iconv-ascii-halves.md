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
