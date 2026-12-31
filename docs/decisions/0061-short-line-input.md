# 0061: Short line input on AArch64

**2026-12-31 · Rejected**

**Scope.** Native AArch64, musl 1.2.6, base
`b05eb58231978c2ab87ebe4cdcc9c657f717cae4cc24d9182a6e49b529b48265`.
One static process used separate, real `fmemopen` streams backed by each
library. The diagnostic only shared setup/teardown allocation and errno
with the initialized host; unexpected growth in the timed reuse case trapped.
Run [52864138815](https://github.com/mkusaka/velc/actions/runs/52864138815)
used 11 interleaved rounds. Values are medians in ns/call.

| Probe | velc | musl |
|---|---:|---:|
| Public `fgets`, n=1 (entry only) | 4.21 | 3.28 |
| Raw `fgets`, n=1 | 4.09 | 3.43 |
| Warm raw `fgets`, n=2 (window and one byte) | 9.41 | 16.50 |
| Warm `fgets`, 16 B with LF | 10.92 | 16.19 |
| Warm raw `fgets`, 16 B with LF | 10.65 | 16.27 |
| Warm `fgets`, wide destination | 11.14 | 16.12 |
| Warm `getdelim`, 16 B reuse | 11.79 | 19.22 |
| Rewind + cold `fgets`, 16 B with LF | 34.65 | 33.41 |
| Rewind + cold raw `fgets` | 34.07 | 33.60 |
| Rewind + cold `getdelim`, 16 B reuse | 39.20 | 37.03 |
| Rewind + `fread`, 16 B | 19.54 | 19.91 |
| Rewind alone | 7.79 | 7.03 |
| Public `memcpy`, 16 B | 2.30 | 2.30 |
| Public `memchr`, 16 B | 4.20 | 12.79 |

The paired velc public-minus-raw increment was 0.31 ns warm and 0.47 ns
cold. It includes entry and lock dispatch, not a contended lock; musl's
ordinary single-thread stream already skips the lock. The public scan and
copy microprobes are controls, not an additive decomposition of the call.
Cold paired gaps were +1.16 ns (`fgets`) and +2.16 ns (`getdelim` reuse),
while warm lines were faster and the small copy was effectively identical.

The first mixed-runtime attempt faulted at startup; a direct errno shim then
collided at link time. The measured probe uses linker wrapping instead.

**Trial.** On AArch64 only, after the first eight bytes of a 9–15 B window
are proved delimiter-free, search the last eight. The overlap avoids a
scalar suffix and cannot hide an earlier delimiter. Keep the long scanner,
refill, copy, growth and lock paths unchanged. Verus/rustc object comparison
passed (798 stdio proof items). In `short_line_span`, replacing the first
`head(bytes, 8)` with `head(bytes, 6)` leaves a gap on a 15-byte window;
Verus rejects the no-earlier-delimiter assertion. The x86-64 trial
[52866741321](https://github.com/mkusaka/velc/actions/runs/52866741321)
keeps `stdio.o` and the five measured link sizes identical to its two
controls. Its guard cases exercise every hit position at lengths 8–17.

**Decision: do not adopt.** Arm [52866736103](https://github.com/mkusaka/velc/actions/runs/52866736103)
passed the guard, name and size checks. Against the identical-binary A/A
controls, cold `fgets` with LF saved 4.15/4.11 ns and reuse saved
10.71/13.53 ns (paired medians). But `fgets` at 8192 B lost 2.87/2.78 ns
without LF and 1.99/2.74 ns with LF. Both regressions exceed A/A drift
and the paired IQRs are above zero. The 256 B growth case also slowed.
Arm `stdio.o` grew by 336 text bytes, all retained by the combined probe.
Keep the baseline. Reopen only for a different fast path that avoids the
long-line losses; do not repeat this variant unchanged.
