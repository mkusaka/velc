# Keep the byte-set scan of x86-64 for one-byte delimiters

**2026-12-31 · Refused**

**Context.** On x86-64 `strcspn`, `strpbrk`, `strsep`, `strtok_r` and
`strtok` look up every byte in a bitmap. With a one-byte set and 8 KiB of
text they take 3.8 to 6.8 times as long as musl 1.2.6, which calls its word
scan there. AArch64 already uses a block scan for this case.

**Tried.** Eleven variants on x86-64. The last one reads up to three bytes of
the set. An empty or one-byte reject set goes to the hidden `__strchrnul`,
as in musl; other sets of up to two bytes are compared directly; longer sets
start the old bitmap loop from the bytes already read. No new assumption was
needed: the extra page-local read is I16, for a call where musl also reads
whole words. Earlier variants used a separate block scan, a wrapper, a
bitmap of stop bytes, a loop per policy, and a dispatch on the set's length.

**Found.** Medians of 36 paired runs of 218 cases against the base, with
equal results in the three programs. Two runs on a Ryzen 9 7950X3D agree
within 0.02 on these cases; a third ran on a slower CPU of unknown model.

| Case | 7950X3D, to base | to musl (base to musl) | Third run, to base |
|---|---|---|---|
| one-byte reject, 8 KiB | 0.09 | 0.35 (3.8 to 3.9) | 0.07 |
| `strspn`, one byte, 8 KiB | 0.66 to 0.67 | 1.00 (1.50 to 1.51) | 0.51 |
| `strspn`, two bytes, 8 KiB | 1.17 | 1.07 to 1.08 (0.91 to 0.92) | 0.77 |
| `strcspn`, three bytes, 8 KiB | 1.33 | 1.08 to 1.09 (0.81) | 1.01 |
| `strspn`, three bytes, 8 KiB | 1.19 | 1.09 (0.92) | 1.01 |
| `strspn`, three bytes, 3-byte match | 1.17 to 1.18 | 1.29 to 1.31 (1.10) | 1.03 |
| `strspn`, one byte, 3-byte match | 0.71 | 1.09 to 1.10 (1.53 to 1.56) | 1.10 |

`scan_set` grows from 110 to 367 bytes and `velc.o` by 257 bytes. The five
linked size probes are unchanged on both targets. All 100 AArch64 objects are
identical, so nothing changes there.

An earlier variant kept `scan_set` byte for byte and still lost 1.32 times
on 8 KiB with a two-byte reject set. Moving the linked text showed why: the
function was at 32 modulo 64 and the base's copy at 0. Exchanging the two
offsets turned 1.32 into 0.76, and offsets of 48 and 16 gave 1.00. The
placement of the last variant was not examined in the same way.

**Good.** The gain for one-byte delimiters is large in all three runs.

**Bad.** Long text with a larger set loses up to a third on one CPU and
becomes slower than musl, where it is faster today.

**Decision.** Keep the present scan. Even if placement explains the whole
loss, callers would see it, so it is not a waiver. No variant is merged.

The last variant has no native proof, wrong-version or suite run, because the
timing refused it first.

**Revisit if** the start of the bitmap loop can be aligned without a change
of flags for the whole library, or the bitmap loop is replaced by one whose
speed does not depend on its place.

**Evidence.** Last variant `35a4ed95` on `3609b63f`:
[both CPUs](https://github.com/mkusaka/velc/actions/runs/52942457903),
[7950X3D](https://github.com/mkusaka/velc/actions/runs/52944437544), [again](https://github.com/mkusaka/velc/actions/runs/52944442726);
[unchanged loop](https://github.com/mkusaka/velc/actions/runs/52920541602), [its placements](https://github.com/mkusaka/velc/actions/runs/52921424140).
