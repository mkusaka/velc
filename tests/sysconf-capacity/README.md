# Bounded native sysconf capacity queries

Run make sysconf-capacity, also part of static-tests, with the normal pinned
offline musl reference. The same C object runs under both libraries
statically, then as one unchanged owned PIE. Strict C/C++ SDK objects match
the pinned headers. The fixture checks numeric limits, unsupported data
models returning -1 without setting errno, contrast with unrecognized
selectors, true 128 thread-specific keys and four destructor rounds in its
one owned thread, physical pages versus a fresh native sysinfo observation,
bounds (not equality) of volatile free/cache pages, and native auxv-derived
signal stack sizes. It changes no resource limit, affinity or policy, and
does not disclose host metrics.

The bounded new selectors cover Linux memory page counts, TSD capacity, TTY
name size, semaphore/message-priority numeric limits, indeterminate
message-queue count and POSIX LP64/unsupported data models. They do not make
additional POSIX subsystem capability or whole-platform conformance claims.
A kernel sysinfo failure returns -1 with its errno without reading an
uninitialized structure; no claim is made about pinned musl's uninitialized
storage behavior on a forced syscall failure.

Verus checks actual selector dispatch, unsigned memory/page math and
signal-stack sizing. Two intentional behavioral mutations (free ram omitted,
LP64 marked unsupported) fail proof before object output. Normal Rust and
verified outputs match byte-for-byte. Kernel resources, raw calling ABI and
ongoing concurrent changes to available memory remain trust boundaries.
