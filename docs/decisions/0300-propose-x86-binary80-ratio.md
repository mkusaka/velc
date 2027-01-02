# 0300: Use an exact ratio proposal for the short binary80 cut

**2027-01-02 · Adopted**

The x86-64 `fscanf` link retains a separate 65-bit specialization of
`scaled::parts` inside `normal_cut80`. For the existing −27 through +27
short-scale window, estimate the binade from numerator and denominator
bit lengths, correct it by a comparison, and propose the 64-bit integer
quotient. Keep the checked exact certificate and its three mutations,
falling back as before if the proposal cannot be certified. This does
not share or replace the narrow scanner engine, the cold binary80
parser, the radix scaler, or the x87 rounding stage.

A host model matched an independent decimal quotient and half-cell
calculation in 259,160 cases, with shifts through 126 bits. Omitting
the binade correction produced a subnormal proposed significand for
8192e-27; certification must reject an unnormalized proposal. This
model is not evidence about executing code, linked bytes, performance,
or the x87 environment. Check for newly retained division helpers
before investing in paired native qualification. No new trust intended.

The first x86-64 verify passed (53319819571), but attribution 53319812172
did not link: the 128-bit division needs `__udivti3`, absent from the
standalone archive. Use the existing binary80 decimal workspace's
unsigned word divider and its unchanged nonzero divisor and register
premises, then test the actual closure.

X86-64 attribution 53321600921 saved 968 B in each `fscanf` and
`sscanf` layout, and 2,744/2,752 B in `strtold`; `strtod` and `wcstod`
were unchanged. `normal_cut80` is 945 B in either scanner layout.
Verify 53321607560 passed. Restore the native floating-input harness,
include the corrected-binade witness under all x87 PC/RC settings,
and pair both scanner and public `strtold` cases before adoption.

Native x86-64 pair 53322762425 confirmed those same sizes and passed all
52 joint timing rows. Seven missed only the 1 ns limit: default
threaded `sscanf` fallback (+0.35%/+3.688 ns), both default hex rows
(up to +3.69%/+2.986 ns), and all four `strtold` fallback rows (up to
+0.60%/+6.001 ns). All `strtold` compact and binade rows improved.
The 1,224 PC/RC records, static/owned PIE, IEEE witness, 16 KiB stacks,
pinned upstream `strtold`, and 1,200 shipped corpus inputs passed with
the existing exclusions. Assembly 53321616693 and certificate controls
53322770190 passed. All 3,314 map verdicts and premises are unchanged;
four explanations differ. No change to the C ABI or the existing
workspace divider's code or nonzero-divisor premise.

Arm pair 53327119786 compared byte-identical scan/strtod objects and
archives and recorded no size deltas. All 52 timing rows met both
limits; 600,000 cases and 12,000 long items matched with the existing
M27 exclusion, and 1,200 corpus inputs passed. Arm asm 53321643419
passed. Both focused Arm verify requests eventually passed
(53321651178 and 53328623816). The runtime and harness are identical
to the tested tree; this is not independent full landing CI.
