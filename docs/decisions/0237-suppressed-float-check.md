# 0237: Keep the suppressed float integer check inline

**2027-01-02 · Trial, not adopted**

Try outlining `whole_and_short` with `cold` and `inline(never)` on x86-64.
Only suppressed float assignments enter this integer/shortness check.
The arithmetic, guards, floating effects and contracts were unchanged.

Native LAND 127 runs `53227548468` and `53227825982` compared both static
layouts, pairing candidate, base, pinned musl and byte-identical A/A.
The extra run includes exact and fractional `%*f%n` rows. The body of
`numeric` shrank from 5,106 to 4,861 bytes, but the new callee and its
frame grew each `fscanf` and `sscanf` link by 112 bytes: 32 executable and
80 unwind. Standalone `strtod` also grew 112 bytes, with no size win in
`strtold`. Writable data and BSS sizes were unchanged. Alternate FILE
suppression also lost 5.13% in the paired median (over 1 ns), versus
A/A middle half -1.04% to +3.77%; no speed qualification was claimed.

Keep the existing body. A smaller caller symbol is not a smaller link.
Revisit only if the integer test itself can shrink while preserving its
suppressed-assignment policy and passing both layout timing gates.
