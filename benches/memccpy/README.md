# memccpy v2 thin-relink measurement

Replay on Linux x86_64 with gcc 14.2/Binutils 2.44:
```sh
bash run.sh S55_TARGET COPY_V2_VERIFIED_OBJECT COPY_V2_ORDINARY_OBJECT 7
```
The runner requires exact S55 archive and matched S56 certified and ordinary
v2 object hashes, and reuses or rebuilds the exact original S56 bench.o.
Only the `velc.o` member changes across 110 members. All three executables
are static and directly call their owned public `memccpy`; the two old
executables are bitwise identical, including to the earlier S56 benchmark
baseline. There is no glibc or musl host fallback. This is a fresh comparison
of v2 only, not a pooled rerun of the original v1 or reference timing.

The 68 original rows have sizes 0, 1, 8, 16, 64, 127, 128, 129, 256, 2048,
4096 and 65536 bytes; aligned or independently unaligned source/destination;
absent, early with later duplicate, or last match. Zero-size timing has
one shape per alignment. An independent byte oracle checks return, copied
prefix, untouched destination suffix/canary and unchanged source.
An additional 108 cases per execution place buffers against inaccessible
pages. The hot-loop uses fixed data, warms up per case, and measures pinned
CPU 7 TSC ticks per call (not core cycles). Nine rounds in randomized cyclic
and reversed order, matched by round; no samples excluded. CPU is AMD EPYC
9V74 under shared virtualization; noise in byte-identical A/A prevents
interpreting small deltas. `samples.csv` is raw; in `summary.csv`, layout
0/1 is aligned/unaligned and mode 0/1/2 is absent/early/last.

Linked public `memccpy` is 107→105 B and the private transfer helper is 2049 B.
Executable GNU size text increases 532331→534395 B (+2064 B). The scan loop
has the same instruction stream (match-branch displacement differs). The
linked function moves from 0x407f30 to 0x408740; the private direct call and
code layout both differ from S55. Thus timing cannot isolate the mover
implementation from code-placement effects.

## Result

All 27 executions passed the exact independent oracle, totaling 1836
timing rows and 2916 guarded fixtures. For the 32 absent/last cases at
64 B and above, paired median change ranged −9.82% to +9.18% (median of
row medians +2.47%). None had a paired A/B lower quartile above both zero
and its A/A upper quartile. A/A separately measured median differences
ranged −8.45% to +7.91% on those rows. The prior v1 increase (+31.1% to
+66.6%) was not reproduced. This gate does not establish exact neutrality.
Early matches showed lower paired medians across all 22 rows (−27.57% to
−6.84%, median −21.82%); this does not imply general application speedup.

| Aligned, absent | Old TSC/call | Old A/A | v2 | Paired median change |
|--:|--:|--:|--:|--:|
| 64 B | 97.7 | 95.7 | 102.1 | +2.75% |
| 128 B | 198.6 | 198.0 | 198.8 | −0.37% |
| 4096 B | 6735.3 | 6885.5 | 6803.5 | +2.23% |
| 65536 B | 115723.2 | 110638.6 | 114841.6 | −2.37% |

Raw SHA256: 6b72fd3d98883e39620952e7c88f659752e732c90193a5b59c7201c35da5bf5f.
Summary SHA256: eb5884a5cdfe3a09224d3d029f8246bd981450f03cb767d019c7a600becc2ec0.

The source-tree copies of the CSV files use LF instead of CRLF; disassembly
lines have trailing spaces removed. No records or numbers changed. SHA-256
of the original portable independent receipt: `92cf93aced05b9bad4e35f2cf6951eb98593f982e0da39dbc7f2e045eccc356e`.
