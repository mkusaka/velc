# Try omitting empty JIS and Korean iconv rows

**2027-01-02 · Trial in progress**

Pinned musl's JIS X 0208 table has seven consecutive empty rows (8–14),
and KS X 1001 has four empty rows (12–14 and 40). Omit only those rows.
The generator checks their exact positions and reconstructs all 16,638
cells. Encode the JIS reverse table in compact row coordinates so the
binary-search comparisons still read a table cell directly. Restoring
the row on a hit gives exactly the same 6,879 reverse entries, in order.
This removes 2,068 value bytes before linking. Zero cannot contribute to
the Korean supplementary Hangul scan, whose first value is U+AC00.

The verified row helpers preserve invalid-cell rejection and reverse
row recovery; exercise a wrong boundary for each. Use the existing
native static and owned-PIE comparison, extended to every affected
EUC-JP and EUC-KR cell and the three JIS reverse encoders, and add
paired forward and reverse timing witnesses. The host reconstruction
is not an executing proof. No new trust, ABI or descriptor change.

The first x86-64 pair (53314730600) saved 1,688 B per layout and passed
static/PIE differential and shipped corpus replay. All four JIS forward
rows failed the joint gate (worst +22.70%/+13.219 ns). There were five
additional ns-only misses in reverse JIS and forward Korean.
Verify 53314714641 passed. Keep one zero JIS row for all seven invalid
rows so the normal checked cell read handles both valid and invalid
values without a separate rejection. This retains 188 value bytes.
The x86-64 pair (53315702784) saved 1,648 B per layout and passed
static/PIE and corpus checks. The same four JIS forward rows failed
(+6.84%/+3.079 ns worst), with seven more ns-only misses. Verify
53315710673 passed. Restore the JIS data and direct access; test the
four Korean rows alone. Keep the Japanese witnesses as controls and
add standard and extended Korean cases.
