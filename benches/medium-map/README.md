# Medium direct-map caching, bounded single-thread churn

A non-acceptance benchmark: the original pair of code generations is S25
versus S26. This is not a claim about all sizes or concurrency. The workload
rotates 512 live blocks with requested sizes varying over a 32-byte band.
For each size seven rounds run the old binary twice (A/A), candidate,
pinned musl and host glibc, verifying payload checksums. The JSONL stores
all 175 observations. CPU nanoseconds/op are distinct from current process
RSS page samples. Test warmup, allocator internals and one pinned EPYC core
are part of the observation. It isn't a comparison of resident payload bytes.

To reproduce with native Linux x86-64 outputs, compile medium-benchmark.c
once with pinned musl-gcc, -std=c11 -O2 -fno-builtin and link its object:
static ld against each version's crt1.o and libvelc.a (old, aa identical
old, new), musl-gcc -static -no-pie for musl; use host cc on the same source
for glibc. Name those five binaries as listed and run
`python3 allocator-aa.py <binary-directory> <allowed-CPU>`. No network or
real service required. The first output from 4,376/16,384/65,536-byte
bands is size-plus-offset performance, not a single exact allocation size.
