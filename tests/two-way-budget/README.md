# Two-Way pair-comparison bound

The actual paired-byte observations in critical factorization, period testing
and the right/left matching loops carry erased costs. A pair means one visit
to a two-symbol observation/comparison site, not one hardware comparison or one
C-string NUL probe. For two windows of H modeled haystack bytes and N pattern
bytes, the live Two-Way factorization, planning and matching perform at most
3H + 5N pairs, even when the pattern is periodic or the match fails. The
binary window excludes out-of-range storage; the C-string window includes its
first NUL and the pattern length excludes its NUL.

Critical factorization uses the increasing potential k+j+r. The online
matcher charges skips and subtracts already-known right-prefix work
(max(memo-k,0)); the proof combines both periodic reuse and nonperiodic
large steps. Previously proved earliest match/no match is retained.
The cost witness is erased. Caller pointer lifetimes, raw byte observations,
NUL-bounded views, and code generation are unchanged trust boundaries.

The verifier-only mutation makes a second real paired observation but charges
it to the same critical iteration. It must violate the budget invariant before
object emission. The independent native bounded oracle compares 14,400
ordinary memmem/strstr/strcasestr results, including periodic, repeated,
folded ASCII, embedded-NUL binary and exact last readable page windows.
A separate wide fixture checks 1,025 windows that include periodic prefixes,
interior mismatches, later hits and both NULs at the last readable word.
The final case matches at the first resumed candidate, before a later match.
The wide budget mutant omits a debit from the screen before Two-Way; the
native fixture checks the result, not the comparison count.
