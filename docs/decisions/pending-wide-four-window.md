# Screen wide substrings by their endpoints on Arm

**2027-01-01 · Adopted**

The step 111 survey (53089213827) found Arm `wcsstr` slow on an overlapping
four-word needle. A broader native survey (53126337691) found 47 losses
across three shapes. Its held run counter fixed only four cases; it was
specific to three equal words followed by a different one. Refuse that
specialization and keep the portable guard fixture.

On Arm, check the last word of each complete NUL-bounded window before its
prefix. For needles of at most eight words, resume the first-word scan at
the next start if the tail hits but the head misses. A tail-first setup
cost 2.18 and 5.28 ns on immediate two- and three-word hits (53133456612).
Retaining the old scan for all such lengths lost four pathological and
eight natural cases (53134235936); check only their first window up front. The lookahead and hand-off preserve the first possible
start, stop at NUL, and never read beyond it. Empty and single-word needles
and the x86-64 search strategy are unchanged. No new external body or trust:
the existing caller view, word-load contract and compiler lowering remain.
The wrong versions skip the first full window or an eligible head start.

The Arm matrix uses 2/3/4/5/6/8/12/16-word needles in 1,000 and 100,000 words,
late hits and misses, 12 pinned rotated pairs, and static musl 1.2.6.
Ratios below are ranges of per-case paired medians in 53132717441, where
the final proof-only invariant was not yet written. A loss needs both
more than 5% and more than 1 ns.

| Shape | Cases | Old losses vs musl | New / old | New / musl |
|---|---:|---:|---:|---:|
| a..ab | 32 | 24 | 0.061–0.708 | 0.286–0.360 |
| ab..b | 32 | 8 | 0.577–1.005 | 0.325–0.840 |
| abab..c | 32 | 15 | 0.112–0.643 | 0.325–0.381 |
| Distinct | 32 | 0 | 0.340–1.009 | 0.325–0.343 |
| Natural text | 32 | 0 | 0.339–1.015 | 0.325–0.423 |

No new case exceeds the musl threshold; natural and distinct cases also
pass against the old Velc. The absent 16-word `a..ab` case in 100,000 words
was 1,109.9 → 68.2 μs (musl 208.2 μs). This is not a universal bound.

Refused: rolling and repeated-run specializations helped the original
case but not the broader matrix. Last-only and two-end screens reached
musl but slowed natural text against the base (53127964230, 53131152536).
Head-first lookahead, fallback after repeated deep misses, low-diversity
prefix selection and unrolling each lost cases (53128775563, 53129618218,
53130413180, 53131866165). The first tail-only timing run also required
updating the checked Arm archive edge before it could run.

The guard fixture checks the native earliest offset on static links and
one PIE with both owners. It uses nonzero letters when `WCHAR_MIN` is NUL,
and checks Arm's binary128 compiler helpers without counting GNU linker
stubs as a provider. The earlier held trial's Arm pad112 movement of
`snprintf` and `pow` disappeared in the offset-base repeat (53125460365);
neither calls this search.
