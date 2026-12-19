# Four-provider replay on the same cloud VM

This is a historical measurement, **not** a performance claim for a
different ELF. It covers the hosted leaf DSO, not a loaded application,
allocator, startup or syscall path. Each JSON manifest records exact ELF
and benchmark source hashes, CPU model, pinned virtual core, sample order
and the SHA-256 of the uncompressed CSV. No hardware isolation is assumed.
The loader-ownership and missing-provider controls are in `benches/`.

Per-profile medians below are ns/call for 4096-byte, aligned addresses.
The compare inputs were equal. In these copy and move rows memory was
disjoint; overlapping and unaligned cases are separate in the raw data.

| Set | Operation | ab989ee | b5e7ebb | glibc 2.41 | musl 1.2.6 |
|---|---|---:|---:|---:|---:|
| Hot | memcpy | 43.32 | 48.58 | 35.47 | 43.98 |
| Hot | memmove | 55.99 | 43.19 | 35.47 | 44.13 |
| Hot | memcmp | 42.83 | 42.09 | 39.21 | 1993.45 |
| Hot | memset | 35.74 | 35.74 | 34.93 | 36.55 |
| Rotate | memcpy | 232.93 | 265.49 | 110.85 | 117.93 |
| Rotate | memmove | 230.24 | 345.53 | 113.09 | 232.86 |
| Rotate | memcmp | 124.44 | 107.07 | 116.68 | 1686.53 |
| Rotate | memset | 55.77 | 61.80 | 62.11 | 83.16 |

The 4 KiB rotating memcpy result is about **2.1 times** glibc's latency;
the hot disjoint memmove and rotating equal memcmp runs also regressed
relative to the prior ELF. Results vary with addresses, code placement,
CPU features, other workloads and cache state. Five hot and three rotating
samples per input on a VM cannot establish repeatability across machines.

To reproduce, build the named commits in separate directories on the same
host, set the two candidate paths to their respective libvelc.so files, and
run the recorded harness version with `--candidate`, `--prior-candidate`,
`--musl-prefix`, `--musl-source`, `--cpu 1`, a fresh `--output`, and
`--cache hot --samples 5` or `--cache rotate --samples 3`. The two archives
retain every raw observation: 672 cases × 4 backends × samples each. For
a given operation, pattern, size, alignment, slot count, stride and provider,
take the median of `elapsed_ns/calls`, not the ratio of sums.
