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

**Timing.** The initial 48-round interleaved run included byte-identical
A/A controls (53216869552). Alternate `%Lf` median ratios of 1.038 and
1.027 for the ordinary and 19-digit cohorts exceeded their A/A quartiles
but were under 5%; repeat on the refreshed base before deciding.

**Refusal.** Both 10,752-case full-divisor matrices and guarded stack,
plus the 4,704 reduced-PC divisor cases, matched pinned musl. The same
run stopped before the wrong version at LAND 126's unrelated thread
probe trust-count check (53216999195); no allowance was changed here.
Integration replaced the probe's unsafe observations (`6482e8c6` base).

**Status.** Repeat pending on the refreshed base. Do not treat the
initial results as full CI, independent review or reviewed-source pins.
