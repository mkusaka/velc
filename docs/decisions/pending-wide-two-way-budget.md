# Bound wide substring work after failed prefix comparisons

**2027-01-01 · Trial**

The endpoint screen can reject a window cheaply, but both ends can match
while the interior differs. The native static musl 1.2.6 comparison
(53136760366) used 100,000 wide `a` words and a needle made entirely of
`a` except one `b` in the middle. Medians below are absent-case μs/call;
late hits, shorter lengths and paired quartiles are in the run logs.

| Needle words | Arm Velc / musl | x86-64 Velc / musl |
|---:|---:|---:|
| 8 | 409.59 / 208.41 | 134.20 / 96.39 |
| 32 | 1,248.23 / 208.74 | 981.99 / 95.91 |
| 256 | 8,754.02 / 206.60 | 6,991.96 / 99.01 |
| 2048 | 68,190.18 / 206.34 | 54,586.98 / 96.80 |

| Entry | Velc | musl 1.2.6 |
|---|---|---|
| `memmem` | Bounded short cases and proved Two-Way | Bounded short cases and Two-Way |
| `strstr` | Bounded short cases and proved Two-Way | Bounded short cases and Two-Way |
| `strcasestr` | Same proved Two-Way with ASCII folding | `strncasecmp` at each start, worst-case quadratic |
| `wcsstr` | Short paths bounded, long candidate comparison quadratic on both targets | Two-Way for multiword needles |

The byte entries go through `verified_find::find` in
`crates/velc-string/src/extended.rs`; see `tests/two-way-budget` for the
live bound and its scope. Musl's entry files are `src/string/{memmem,
strstr,strcasestr,wcsstr}.c`. No other listed Velc entry has the same gap.

Try retaining the wide screens with a budget proportional to needle length
for matched words in failed windows. On exhaustion, resume at the next
unexcluded start with Two-Way over checked wide elements. Reuse the byte
finder's pure factorization, skip, periodicity and budget lemmas; its byte
execution is unchanged. Measure object bytes, the original 160 cases and
the interior-mismatch cases before adoption. No new trusted body.
The first verifier runs (53137925632, 53137930024) stopped on ghost integer
typing, before proving any of the new functions. Arm then proved 747
items with zero errors, but ordinary rustc rejected a re-export of a
proof-only view (53139522403). Scope the import to ghost builds. Both
native comparisons then reached musl in the whole expanded matrix
(53140083163), but a fixed budget switched some sparse matches too early.
Credit one comparison per skipped start, up to the original cap; the paid
prefix work is still linear in haystack plus needle length. Endpoint
checks protected the x86-64 frequent shapes (53141686707) but that build
still missed musl on the long x86-64 interior case. Hoist the constant
split word in Two-Way. On step 116, keep the exact old Arm tail loop
through three words and the old x86-64 head loop below eight words. Both
remaining paths use the same credited tail screen and word Two-Way.
Scan runs of rejected split words before trying either half. Charge each
rejected start once and reuse the successful check when opening the right
half. This avoids restarting the full matcher on every split-word miss.
