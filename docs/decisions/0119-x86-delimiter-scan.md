# 0119: Scan for one-byte delimiters by blocks on x86-64

**2026-12-31 · Adopted**

**Context.** On x86-64 `strcspn`, `strpbrk`, `strsep`, `strtok_r` and
`strtok` looked up every byte in a bitmap. With a one-byte set and 8 KiB of
text they took 3.8 to 6.7 times as long as musl 1.2.6, which calls its word
scan there. AArch64 already uses a block scan for this case.

**Decision.** A small out-of-line function sends an empty or one-byte reject
set to the hidden `__strchrnul`, as musl does, and every other set to the old
bitmap function, whose code is unchanged. The aim is parity with musl; a loss
against the former velc is accepted where the result stays near musl.

**Found.** Medians of 36 paired runs of 218 cases; the new, base and musl
programs gave equal results. Three runs on an EPYC 9454P, two on a Ryzen 9
7950X3D and one on a Xeon Gold 5520+:

| Case | New to base | New to musl | Base to musl |
|---|---|---|---|
| one-byte reject, 8 KiB, AMD | 0.09 | 0.35 | 3.8 to 3.9 |
| one-byte reject, 8 KiB, Intel | 0.07 | 0.44 to 0.45 | 6.7 |
| `strcspn`, one byte, 3-byte match | 0.71 to 0.89 | 0.56 to 0.64 | 0.64 to 0.88 |
| `strcspn`, three bytes, 8 KiB | 1.00 | 0.81 to 0.99 | 0.81 to 0.99 |

No case that was at or below musl is now above 1.10 times musl. `velc.o` grows
by 11 bytes. The five linked size probes are unchanged. All 100 AArch64
objects are identical, and a timing run on a Neoverse-N1 shows no difference.

**Losses.** `strcspn` with two bytes and a 3-byte match takes 1.03 to 1.10
times the base (0.37 to 0.49 of musl) for the extra call. Functions whose code
is unchanged moved in the linked program: `wcrtomb` takes 1.13 to 1.15 times
the base (1.57 to 1.63 of musl, from 1.39 to 1.43), `setenv` 1.10 to 1.14,
and `strcpy` up to 1.33 on the Xeon; the last two stay below musl. Smaller ones
of the one Xeon run: `getc` 1.14 (at most 1.06 of musl), `strtol` 1.15. A small
program that links one of the five functions grows by 200 to 216 bytes, about
5%: `strcspn` from 3921 to 4137, against 2445 to 2763 for the five in musl.

**Refused.** The dispatch inlined in each caller moved the bitmap loop: long
two- and three-byte sets took up to 1.32 times the base on AMD, and a short
`strspn` on the Xeon went from 0.96 to 1.31 of musl. A variant that also
compares two-byte sets directly lost the same way on long three-byte sets and
grew `velc.o` by 257 bytes. In an earlier trial, exchanging the places of the
new and old copies of the unchanged loop turned a loss of 1.32 into 0.76.

**Trust.** I16 now also covers these x86-64 calls, where musl reads whole
words too. There is no new assumption or trusted function.

**Bad.** The speed of the bitmap loop still depends on its place in the
program, so another link order can bring the refused losses back.

**Revisit if** the bitmap loop is replaced by one whose speed does not depend
on its place, or a program shows one of the losses above.

**Evidence.** EPYC [1](https://github.com/mkusaka/velc/actions/runs/52946228860), [2](https://github.com/mkusaka/velc/actions/runs/52946235061),
[3](https://github.com/mkusaka/velc/actions/runs/52946953559); Ryzen [1](https://github.com/mkusaka/velc/actions/runs/52946241510),
[2](https://github.com/mkusaka/velc/actions/runs/52946946544); [Xeon](https://github.com/mkusaka/velc/actions/runs/52959570917);
[AArch64](https://github.com/mkusaka/velc/actions/runs/52964860624).
Refused: [inlined, Xeon](https://github.com/mkusaka/velc/actions/runs/52945611152), [EPYC](https://github.com/mkusaka/velc/actions/runs/52945570634),
[two-byte compare, Ryzen](https://github.com/mkusaka/velc/actions/runs/52944437544), [places](https://github.com/mkusaka/velc/actions/runs/52921424140).
