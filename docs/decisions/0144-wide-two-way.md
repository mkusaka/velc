# 0144: Bound wide substring work after failed prefix comparisons

**2027-01-01 · Adopted**

The endpoint screen adopted in [0138](0138-wide-search-by-last-word.md)
could compare a long matching prefix at every start when both endpoints
matched but the middle did not. The first matrix did not sample that
shape. Run 53136760366 measured the original interior-mismatch problem.
For a 100,000-word haystack, paired run 53146615618 compared step 116,
step 117 and static musl 1.2.6 in the unpadded layout.

| Interior mismatch, absent | Arm base → new / musl, μs | x86-64 base → new / musl, μs |
|---:|---:|---:|
| 32 words | 1,251.7 → 99.5 / 210.9 | 572.2 → 67.8 / 69.7 |
| 256 words | 8,773.9 → 99.4 / 206.0 | 3,314.6 → 68.6 / 81.7 |
| 2,048 words | 68,373.5 → 109.8 / 209.2 | 37,551.5 → 71.9 / 71.5 |

Keep the old Arm loop through three words and the old x86-64 loop below
eight. Longer scans credit one extra matched prefix word per candidate
advanced, capped at twice the needle length. On exhaustion, resume at the
next unexcluded start with Two-Way over checked wide elements. The shared
factorization, period, skip and budget lemmas bound Two-Way to 3H + 5N
pairs. The screen spends at most H + 2N admitted prefix comparisons,
plus a final window and constant work at each start. Tiny scans have a
fixed per-start bound. The guarded oracle checks earliest results, not the
cost; a wrong version skips a debit. No new external body or trust.

Native comparisons in 53146615618 covered all 160 original cases, 18
interior cases and the ten earlier short controls. No new-path case in the
178-case matrix lost to musl by both more than 5% and more than 1 ns. The
original x86-64 bounded cases still include losses to musl. The unpadded
x86-64 frequent matrix rows passed against step 116, but the separate
32-word absent three-word control (`shape2`) lost: 13.331 ns vs 9.845 ns
for step 116 and 9.848 ns for musl. On Arm the four natural three-word
rows moved −0.51% to +0.31% unpadded and −0.03% to +0.02% at pad112
(ratios of medians); the old loop's instructions match. Other pad112
movements do not support a general placement claim. Isolated linked
`wcsstr` text grew by 1,260 B on Arm (4,420 → 5,680) and 960 B on x86-64
(4,061 → 5,021) over step 116. The byte entry archive members match on both.

| Other entry | Velc | musl 1.2.6 |
|---|---|---|
| `memmem` | Bounded short cases and proved Two-Way | Bounded short cases and Two-Way |
| `strstr` | Bounded short cases and proved Two-Way | Bounded short cases and Two-Way |
| `strcasestr` | Proved Two-Way with ASCII folding | `strncasecmp` at each start; worst-case quadratic |

The byte entries go through `verified_find::find` in
`crates/velc-string/src/extended.rs`; see `tests/two-way-budget`. Musl's
counterparts are in `src/string`. No other requested entry had a Velc-only
quadratic tail. The word fallback shares the proofs without changing the
byte engine. Fixed early credits, head-only scans and unhoisted split-word
checks were tried; they switched sparse cases too early, kept a long case
behind musl, or changed the short loop's emitted instructions.
