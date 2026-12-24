# Measured backward AVX-512 alignment change

The candidate's hosted primitive ELF SHA-256 is
`4dd74f90c196cb5d136bed996f58ff5a35b979550aeb4e8c9397fc9e40b86db4`.
This was also the exact artifact used for the guard-page and differential
checks. No new trusted operation was introduced, and regular rustc emitted
the same object.

For the 4096-byte, right-one-overlap `memmove` fixture on one AMD EPYC cloud VM,
medians in ns/call:

| Cache | Prior velc | Aligned velc | glibc 2.41 | musl 1.2.6 |
|---|---:|---:|---:|---:|
| Hot | 58.33 | 38.17 | 49.95 | 1270.86 |
| Rotating | 87.13 | 78.34 | 79.46 | 1299.57 |

Each case has five paired observations for each provider; the JSON binds
the original CSV content hashes. This fixture is not general performance
parity: the aligned disjoint rotating move remained 275.10 ns versus
127.06 ns for glibc. A separate broad copy-threshold experiment was
rejected because it regressed rotating memcpy. See the other replays for
past artifacts. These are per-routine timings of a hosted DSO, not the
owned dynamic loader or an application workload.
