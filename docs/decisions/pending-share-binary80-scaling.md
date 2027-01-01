# Share the x86-64 binary80 ring scaling body

**Trial.** Compile `scale80` once instead of inlining the same alignment,
scaling and cut sequence into both `normalize80` and the prepacked scanner
bridge. Keep the compact and short-integer admissions and the same
`scan=true` ring policy, initialized-cell rights, quotient/cut obligations
and x87 step. No ABI or assurance claim changes.

**Initial result on LAND 126 (`717c6b83`).** `fscanf` and `sscanf` each
lost 480 executable and 168 unwind bytes in both layouts (53216869487).
`strtold` lost 416/432 file-backed bytes; no other surveyed link changed.
The single `strtod` object and its matching rustc counterpart changed;
1,649 dynamic ABI records matched (53216995487). All 74 affected public
verdicts stayed in their previous classes.

**Timing.** Interleaved LAND, candidate, musl and byte-identical A/A in
both layouts. The 48-round repeat at `6482e8c6` (53217924553) found no
median loss exceeding both 5% and 1 ns. Alternate `%Lf` still went from
147.06 to 152.97 ns (paired 1.043, A/A Q3 1.013), versus 215.56 ns for
musl. The default `%Lf` and 19-digit cohorts both fell within A/A.
In the 64-round text repeat (53217924021), long decimal `strtold` was
0.956/0.969 of base and no row exceeded both thresholds.

**Refusal.** Both 10,752-case full-divisor matrices and guarded stack,
plus the 4,704 reduced-PC divisor cases, matched pinned musl. The same
run stopped before the wrong version at LAND 126's unrelated thread
probe trust-count check (53216999195); no allowance was changed here.
Integration replaced the probe's unsafe observations (`6482e8c6` base).

**Refreshed native checks.** 53217924460 passed the two full-divisor
matrices, both guarded-stack fixtures, 4,704 reduced-PC divisor cases,
text/scanner binary80 default and exact-IEEE checks, plus the 792-record
short/prepacked matrix. A clean `div_pass` verified; extra halving failed
at the intended quotient assertion without emitting an object. Verified
`strtod` and `scan` match their rustc and shipped objects. Contracts-table
and contracts-only checks passed. Object/ABI and Arm receipts pending.
