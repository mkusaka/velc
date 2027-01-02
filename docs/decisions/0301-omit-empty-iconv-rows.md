# 0301: Try omitting empty JIS and Korean iconv rows

**2027-01-02 · Trial not adopted**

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

Korean-only x86-64 pair 53316695739 saved 608 B per layout (752 B
less read-only data, 144 B more text). The 220 corpus inputs and the
guarded static/owned-PIE checks passed. All Korean cases passed the
joint gate; extended Hangul improved by 208–245 ns. Alternate layout
single-thread ASCII missed by +5.02%/+1.447 ns (A/A upper quartile
+4.91%). Six other rows missed only the ns cap. Repeat unchanged;
retain the losing run. Verify 53316702789 passed and all 3,314 map
rows and trust annotations matched the baseline. The first mutant
selection 53316716629 failed on the replacement pattern; the corrected
wrong-row control 53317121164 passed. The repeat 53317586570 saved the
same bytes and failed both alternate ASCII rows (+6.76%/+1.243 ns and
+6.07%/+1.117 ns), with three more ns-only misses.

Korean-only Arm pair 53318078139 saved 508 B in each layout (688 B
less read-only data, 180 B more text). It matched 841 charset records,
the guarded static/owned-PIE differential and 220 corpus inputs. Five
of 44 rows failed: all four standard Korean rows (up to +7.55%/+5.142 ns)
and default threaded IBM1047 replacement (+6.57%/+24.687 ns). Nine more
were ns-only misses. Arm verify 53317078030 and exact x86-64 assembly
53316709173 passed; exact Arm assembly 53317085755 was still running
at the last check. The combined zero-row revision's assembly passed on
both CPUs (53316095504/53316088313); its Arm pair 53316081510 failed,
with details unchecked.

Keep the original tables. No runtime, harness, proof or trust change ships.
