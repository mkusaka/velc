# Try a rolling window for four wide words on Arm

**2027-01-01 · Trial**

The paired step 111 native survey (Actions 53089213827) found Arm
`wcsstr` 13.6% slower on late, overlapping four-word needles in both tested
alignments. The current short search screens by the first word and reloads
its suffix at each candidate. musl 1.2.6's `src/string/wcsstr.c` uses a
critical factorization and can reject these windows at the last word.

For four words on AArch64, keep the first three words of the current
window in registers and read only the next word. Check the incoming word
for NUL before rolling the window. The loop keeps the same earliest-match
contract and does not read any word after NUL. Other lengths and the x86-64
search keep their old paths. This needs no new external body or assumption;
the raw C view and the existing word-load contract still delimit the proof.

The wrong version exchanges the first two words in the equality test.
The existing guarded fixture exercises overlap, earlier occurrences, both
NULs at protected-page boundaries, and the separate `wcswcs` entry. The
first paired job (53090393004) stopped in the Arm fixture's reference link:
its printf needs libgcc's binary128 conversions. The fixed fixture names
that archive on both static links and checks it in the link maps. The
second Arm fixture run (53090944377) found an additional LOAD line; keep
the map check and distinguish GNU ld's synthetic linker stubs from inputs.
The first x86-64 job ran the timings but failed on a stray Python trailer.
The third Arm run (53091468049) reached the fixture's oracle, which used
WCHAR_MIN as a letter; it is NUL with unsigned wchar_t. Keep four letters but
use a nonzero minimum in this case. Run 53092365157 passed the repaired
fixture on both targets. The explicit warmup trial reduced the Arm long
case from 239 to 170 μs (musl 210 μs), but slowed survey-3 strtol by
1.15–1.75 ns across three layouts. The parser body was unchanged and
its address moved by 116 bytes, losing 16-byte alignment in all three.
Do not adopt that trial. Zero initialization removed its unrolled warmup
but the inline variant (53121507573) still lost 2.01 ns for strtol,
1.22 ns for pow and 3.47 ns for fprintf-str at the 112-byte placement.
Outlining this loop (53122372037) slowed every surveyed Arm search shape
and still lost about 2 ns for strtol in two placements. Refuse it as well.
The next trial screens by the last word first, reading the preceding three
only when that word matches. They are already in the validated prefix.
The short-search matrix found a 2.69 μs loss on sparse four-word needles;
strtol and pow also lost time (53123352831). Refuse terminal screening.
Try counting the run only for three equal words followed by a different
one. Other needles keep the old search. The new mutant asks for four
predecessors and must be rejected for missing a valid window.
The initial x86-64
assembly check (53090537001) caught
the shifted line number of the unchanged alias assembly. Refresh the
ledger without changing the premises, then rerun the check. Adopt
only if the proof, wrong version, linked differential and paired timing
checks establish a win without a regression. A stable result for this
needle does not establish general substring performance parity.
