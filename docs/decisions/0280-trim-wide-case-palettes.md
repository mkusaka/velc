# 0280: Drop unused wide-character palette entries

**2027-01-02 · Adopted**

The regex link retained a 14,764-byte wide-character table. Its 3,179
endpoints select 187 property triples and 170 case deltas. Drop the
unused zero tails (620 value bytes), retaining the exact interval words
and the two-bound search. A [prior trial](0246-pack-wide-case-lower-bound.md)
changed the search and lost class-match speed.

The decoder uses nonpanicking reads, treating absent padding as zero.
The original arrays reconstruct exactly, and all 1,114,112 code points
from the old table reproduce the pinned musl oracle digest. The const
checks and Verus chunk obligations cover every endpoint and live index.
Keep the existing endpoint, slot and case-order wrong versions. No new
trust, changed public contract or C ABI change.

Initial proof runs failed at `spec_slice_len` (53280713485), then hit
budgets (53281540783) or missed result facts as well (53282457632).
The implicit-zero model reached the final certificate before hitting
its default budget (53284211513). Keep that certificate intact: prove row
validity and partition in separate lemmas. Final verify x86-64
53285017083 and AArch64 53286261181 passed. All 3,314 source-map rows
are identical; no proof limits changed.

| Native pair | Default / alternate file-backed savings | Timing |
|---|---:|---|
| x86-64 53286274186 | 544 / 544 B | 44/44 joint passes |
| AArch64 53286268393 | 540 / 540 B | 44/44 joint passes |

Read-only bytes fell 624 B on both CPUs; text grew 80 B on x86-64 and
84 B on Arm. Data, BSS, unwind and musl sizes were unchanged. The
pinned generator, full Unicode C/C.UTF-8 in native static and owned
PIE, and 449 shipped regex/fnmatch inputs passed on both CPUs with
existing exclusions.

X86-64 had 12 individual-limit misses: nested (2), repeated tags (4),
backref (2), backref miss (1), UTF-8 class (2), and alternate wide-alpha
(1). Extrema: repeated tags +2.34%/+11.612 ns and alternate wide-alpha
+5.19%/+0.400 ns. Arm had six: UTF-8 class (4, worst +1.21%/+7.077 ns,
within its A/A ratio band) and alternate fnmatch (2, worst
+1.82%/+1.428 ns). No row exceeded both limits. Earlier checked-read
pairs 53281642160/53281918887 are not the adopted runtime evidence.

Assembly x86-64 53285023725 and AArch64 53287530071 passed. Focused
wrong versions passed on x86-64 53286280953 and AArch64 53287536415.
Keep the smaller palettes under the joint timing gate. This is scoped
native work evidence, not independent full landing CI.
