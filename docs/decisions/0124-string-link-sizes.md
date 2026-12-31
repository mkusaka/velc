# 0124: Share the scans that strlcat and strcasestr link

**2027-01-01 · Adopted**

**Context.** A static program that calls one function was compared with musl
1.2.6; the startup code of each library is subtracted. `strlcat` on AArch64
was 912 bytes above musl and `strcasestr` 688 bytes on x86-64. In both, all
code was inlined into the one entry: `strlcat` had four scans for a NUL, and
`strcasestr` a second length scan, two factor loops and three loops that
compare with case folded.

**Decision.** `strlcat` scans both strings with one hidden block scan.
`strcasestr` calls `strlen`, which startup links anyway, and runs both
factor searches in one loop. On x86-64 its three comparison loops are one
function too. An empty needle returns at once. No entry contract is weaker;
`strlen` asks its caller for less.

**Found.** Bytes above the empty program of the same library:

| Function | CPU | Before | Now | musl | Above musl before, now |
|---|---|---|---|---|---|
| `strlcat` | AArch64 | 1544 | 732 | 632 | 912, 100 |
| `strlcat` | x86-64 | 656 | 432 | 881 | below |
| `strcasestr` | x86-64 | 1040 | 752 | 352 | 688, 400 |
| `strcasestr` | AArch64 | 1112 | 892 | 368 | 744, 524 |

The three `strerror` functions lose 96 to 112 bytes on x86-64, where they
now call `strlen` too.

Medians of 36 paired runs of 285 cases, equal results in all three libraries,
twice on an AMD EPYC and once on a Neoverse-N1. No `strlcat` or `strcasestr`
case that was at or below musl is above 1.10 times musl.

**Losses.** `strcasestr` takes 1.14 to 1.25 times the base on x86-64 (0.26 to
0.74 of musl) and up to 1.23 on AArch64 (0.34 to 1.06 of musl). A match at the
first byte was slower than musl before and still is: 1.05 to 1.19 on x86-64,
1.95 to 2.37 on AArch64. `strlcat` with a full 8-byte buffer takes 1.78 and
1.31 times the base, 0.62 and 0.55 of musl; on x86-64 8 and 250 bytes take
1.19 (0.68 of musl), and two copies that musl did faster already are 1.10 and
1.11 (up to 2.10 and 1.37 of musl). `bsearch`, whose code is
unchanged, measured 1.11 to 1.12 of musl on x86-64 in all three new programs;
the base measured 1.01, 1.11 and 1.00. An unchanged short `strspn` takes 1.13
times the base on AArch64 (0.95 of musl).

**Refused.**
- The search of musl for `strcasestr`, which compares at every position. It
  would reach parity in size, but its time grows with the product of both
  lengths. The Two-Way search has a proved linear bound, and the string suite
  searches 4 MiB for a needle of 32 KiB. The remaining 400 and 524 bytes are
  mostly the price of this bound.
- The shared comparison loop on AArch64. It saves 116 bytes more, but short
  needles went from 0.75 and 0.88 to 1.11 and 1.15 of musl.
- `strlen` for the rest of the source in `strlcat`. It saves 44 bytes more
  on AArch64, but scans the copied part again: 4000 bytes cut in half went
  from 0.80 to 1.15 of musl.

**Trust.** No new assumption or trusted function. **Revisit if** a smaller search with a linear bound is proved.

**Evidence.** [AArch64](https://github.com/mkusaka/velc/actions/runs/53006631467); EPYC [1](https://github.com/mkusaka/velc/actions/runs/53006605033),
[2](https://github.com/mkusaka/velc/actions/runs/53008521170). Refused forms: [AArch64](https://github.com/mkusaka/velc/actions/runs/53005119629), [EPYC](https://github.com/mkusaka/velc/actions/runs/53005094034).
