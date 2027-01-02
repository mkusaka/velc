# 0262: Keep normalized x86-64 exact decimal powers in the table

**2027-01-02 · Trial not adopted**

Store the first 28 powers of five in 64-bit words. Reconstruct the rest
on x86-64 with a 64-by-64 product by `5^27`, then apply the original
normalization shift. The ratio check uses the odd factor itself.
AArch64 retains its normalized table representation. Constant assertions
match all 55 entries against the original; a wrong product index fails
at the equality assertion in isolated const evaluation.

Native x86-64 size, LAND 128 baseline 53241748513 and trial 53245688491:
`fscanf` −600/−592, `sscanf` −600/−608, `strtod` and `wcstod`
−592/−584 each, `strtold` −664/−656 file-backed bytes (default/alternate).
The read-only reduction covers up to 64 bytes of extra code and 16 bytes
of unwind; initialized writable data and BSS do not change.

Native paired x86-64 run 53246748116 had twelve rows over both gates:
`strtod/fraction` (+5.26–7.03%, +3.58–4.75 ns), `strtod/positive`
(+6.87–8.10%, +4.07–4.88 ns), and `wcstod/fraction` (+5.28–6.65%,
+3.92–4.77 ns), each in both layouts and both thread conditions. Ordinary
negative and positive scales therefore pay for the reconstruction. The
scanner and converter differential tests passed and the shipped corpora
had no findings. Keep the table; a retry must avoid per-value product and
normalization costs. No source or assumption change ships.

Both CPU verify runs passed (x86-64 53245693556, AArch64 53245846439);
x86-64 mutants 53246332253 and asm 53245853104 passed. The 3,314
source-attributed verdict classes and assumption lists did not change;
43 explanatory rows counted one additional ordinary Rust helper.
Run 53246880940 was rejected before Kani: `strtod` is not listed for
x86-64. No Arm timing or bounded qualification is claimed.
