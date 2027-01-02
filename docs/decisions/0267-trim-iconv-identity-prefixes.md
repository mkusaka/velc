# 0267: Do not use variable-length iconv page suffixes on x86-64

**2027-01-02 · Trial not adopted**

Omit each legacy page's leading run of bytes that map to themselves.
Keep reverse lookup's identity preference, first-match order and
replacement byte. Do not change the multibyte tables or conversion
cursor, error and overlap behavior.

Regeneration from pinned musl 1.2.6 gave 6,904 suffix bytes instead of
15,360, before descriptors. All 7,680 original values reconstructed;
other tables and aliases stayed identical. The reverse-selection model
matched 26,070 cases and detected a late prefix boundary in every page.

The first x86-64 size build (53264937429) failed to link because a proved
index operation still emitted `panic_bounds_check`. Use a nonpanicking
checked read without changing its result contract. On that revision,
verification (53265605589), assembly checks (53265641563) and the prefix,
single-byte and direct-output wrong versions (53265647314) passed.
All 3,314 source proof-map rows were identical. No new trust was added.

The x86-64 pair (53265618402) saved 7,840 file-backed bytes per layout:
read-only data fell 8,448 B, text grew 128 B and initialized data grew
480 B; BSS and unwind were unchanged. Static all-page differential,
UTF-8/16 static and owned-PIE checks and saved corpus reached timing.

Refuse on speed: 20/28 rows failed both prior limits. All four rows in
each of the ASCII, mixed, dense, IBM1047 and replacement workloads failed.
Their worst losses were +6.58%/+1.969 ns, +9.50%/+2.006 ns,
+12.72%/+2.534 ns, +11.41%/+1.967 ns and +44.51%/+115.257 ns respectively.
Ordinary reverse lookup improved; the UTF-16 control passed. AArch64
was not measured. Keep the variable-suffix runtime out of the lane.
