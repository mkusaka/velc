# x86-64 measurements, 2026-12-18 JST

On one AMD EPYC 9V74 machine, 13 shuffled rounds, CPUs 0–3; fixed
single-CPU for the one-worker runs. The same C object linked with each
allocator checked its checksum on every run. Values are median wall ns
per malloc/free pair across workers; “A/A” is a byte copy of the old ELF.
System glibc and pinned musl 1.2.6 are separate baselines.

| Workers / per-worker batch / size | Original | A/A | Sharded | musl | glibc |
|---|---:|---:|---:|---:|---:|
| 1 / 1 / 32 B | 11.43 | 11.76 | 8.73 | 192.15 | 8.90 |
| 1 / 16 / mixed 16–512 B | 12.71 | 12.07 | 10.48 | 237.01 | 9.09 |
| 2 / 16 / 32 B | 52.58 | 57.59 | 8.30 | 158.54 | 8.54 |
| 4 / 16 / 32 B | 115.44 | 93.08 | 9.49 | 160.38 | 7.20 |
| 4 / 16 / 512 B | 154.76 | 125.17 | 8.15 | 576.02 | 10.09 |
| 4 / 16 / mixed | 111.35 | 103.47 | 16.14 | 346.14 | 5.21 |
| 4 / 64 / mixed | 129.29 | 119.54 | 22.98 | 281.87 | 10.17 |

A second CPU set (3–6) on the same host also showed improvement on all
contended mixes, but noisy or inconclusive results on a single worker's
mixed batches. These are warm pthread allocation bursts, not whole-program
or universal heap rankings or memory constraints. The glibc path still wins
on multiple mixes. The checked cold-path retention policy can spend extra
warm pages in exchange for reduced lock traffic.

## Repeat after alignment API integration

The final 42-check allocator object (SHA-256 d37cc832d7ef7c23771df81b9fc0c9ae9a025c4047a18577653dc4c95429b425) retained the contended improvement. These are fresh, independently shuffled measurements on CPUs 0–3 using the same seven cases and checksums; repeated medians vary with scheduling. The table above and `observed.tsv` refer to the preceding 41-check object. Full final timing rows are in `observed-final.tsv`. No elapsed-time threshold is enforced.

| Workers / batch / size | Original | A/A | Final | musl | glibc |
|---|---:|---:|---:|---:|---:|
| 1 / 1 / 32 B | 13.31 | 16.86 | 10.96 | 195.91 | 10.32 |
| 1 / 16 / mixed | 16.33 | 13.87 | 13.97 | 319.44 | 10.90 |
| 2 / 16 / 32 B | 57.08 | 57.48 | 10.97 | 186.01 | 7.49 |
| 4 / 16 / 32 B | 136.05 | 89.36 | 9.82 | 152.50 | 8.22 |
| 4 / 16 / 512 B | 112.38 | 103.38 | 16.69 | 770.61 | 14.62 |
| 4 / 16 / mixed | 98.93 | 114.77 | 30.84 | 317.50 | 8.16 |
| 4 / 64 / mixed | 106.50 | 130.60 | 14.84 | 294.23 | 13.10 |
