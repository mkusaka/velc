# Bounded-vector dispatch experiment

Historical A/B evidence, **not** a score for every subsequent build.
The after library was built from the memory code at c9c5903 and before at
a8daf51. See the manifests for the exact four ELF hashes. Reference glibc
is the host 2.41 build; musl is built from the pinned tag with its own
loader. CPU: virtual AMD EPYC 9V74. 672 cases per provider, hot on CPU 1
with seven repetitions, rotating on CPU 2 with three. Each CSV records
medians and ranges in ns/call; statistics weight neither application
frequency nor bytes. VM scheduling and cold-cache behavior vary.

| Aligned hot case | Before | After | glibc |
|---|---:|---:|---:|
| memcmp, 64 equal bytes | 7.55 | 3.69 | 2.82 |
| memcmp, 4096 equal bytes | 44.95 | 42.77 | 39.31 |
| memmove, 4096 bytes right by 1 | 112.88 | 54.26 | 50.09 |
| memmove, 4096 bytes left by 1 | 69.58 | 42.06 | 46.42 |

Many small comparisons and copies still lag glibc. The history here is
retained to identify regressions rather than claim general parity.
To compare new builds, run `benches/run.py` with `--candidate` and
`--prior-candidate`; the suite enforces provider ownership. See
[methodology](../../benches/README.md).
