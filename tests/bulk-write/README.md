# Native buffered-prefix writev

A native fd-backed FILE that cannot buffer the incoming write may present
its already admitted pending bytes first and potentially large new body
second in one Linux writev. It does not alter cookie, memory or unbuffered
FILE paths. Once the pending prefix is fully written, the existing checked
single-region transfer handles any remaining body. Total vector length
must fit ssize_t. The accepted prefix and body counts are independently
machine-checked. Zero and oversized returns are treated as EIO.

The native candidate retries EINTR, accounts for a partial result crossing
the iovec boundary, and never reports old pending bytes as newly written.
On error it keeps any previously admitted, unsent bytes available for later
flush, and reports the new body as short. This retains velc's existing
rollback policy, unlike musl's policy of dropping the pending tail in this
error path. Neither all nonblocking schedules nor fault-injected errno at
every backend are claimed to match musl. Successful native blocking pipe
bytes match exactly against pinned musl from the same C input object.

The optional CPU-time workload times a six-byte buffered marker plus a
larger fwrite, with private tmpfile and repeated rewind to bound storage.
All recorded bytes are checked. For tests/bulk-write/measure.py, supply a
directory with binaries musl, glibc, old, aa, new, and owned, all built from
one bench.c object; aa must be byte-identical to old. The timing runner
interleaves the binaries in 13 randomized rounds on one eligible CPU,
checks an identical digest, and reports medians and extrema. This does not
measure general stdio or application throughput.
