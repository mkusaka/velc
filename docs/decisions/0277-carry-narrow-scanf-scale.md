# 0277: Keep the narrow scanf text bridge

**2027-01-02 · Trial, not adopted**

Pass the checked decimal scale directly instead of formatting and parsing
it again. Keep the exact narrow arithmetic, the old private ABI, public
text conversion, and the existing hexadecimal, long-double and AArch64
routes. This is not the binary80-ring fallback trial.

Native x86-64 links (53273305947, confirmed by 53273771697) save 1,104 B
for `fscanf` and 1,168 B for `sscanf` in each layout. The 1,508 B ratio
parser wrapper leaves both roots, the 5,106 B exact engine stays, and the
new bridge is 805 B in `fscanf`. `strtod`, `strtold` and `wcstod` section
sizes and pinned musl footprints did not move.

X86-64 differential and guarded native static and interpreter tests,
including the distinct IEEE extended witness and saved corpus, reached
paired timing. Verification passed on x86-64 (53273311700) and AArch64
(53273376643). X86-64 wrong versions (53273364773) and both assembly jobs
(53273370430, 53273381797) passed. All 3,314 verdict classes and assumption
lists stayed unchanged; only explanations changed. No new trusted body.

Reject on x86-64 paired timing (53273771697). Twenty-two of 112 rows
failed the frequent/rare gate; three also exceeded both prior limits.
Alternate `fwscanf` words lost up to 6.58%/28.346 ns and suppressed
`sscanf` up to 5.58%/15.946 ns. Other worst losses were `sscanf` exponent
4.74%/7.314 ns, `fscanf` exponent 3.89%/7.560 ns, extended `fscanf`
3.00%/5.200 ns, and fractional `strtold` 1.77%/1.546 ns. Rare `fscanf`
hexadecimal and narrow hexadecimal lost up to 2.846 ns and 2.038 ns
respectively and remained slower than musl. No AArch64 timing claim.
The size benefit is not enough to ship this runtime change.
