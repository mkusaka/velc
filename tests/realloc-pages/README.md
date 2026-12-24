# Page-backed realloc on Linux x86-64

For growth beyond usable capacity, directly allocated mappings of at least
64 KiB with the ordinary 32-byte data offset and a page-multiple backing
extent may be extended or moved by Linux. Small pool allocations, larger
alignment offsets, shrinking, and the mmap-only diagnostic control keep their
original paths. A kernel refusal tries the existing allocate/copy/free
transaction before reporting failure. It is not a cache or a Linux-specific
promise made to the C caller that its address will change.

The actual checked allocator decides the page count and handles the same
pointer, different pointer, and unchanged-on-failure cases. The kernel
remapping/data-preservation, caller ownership, exposed C addresses and header
updates are explicit trusted preconditions/boundaries, not a kernel proof.

The paired static and same-PIE fixture writes and checks every prefix byte
during wide size and alignment changes. Three isolated candidate children
exercise a real move with fresh mmap denied; denied remap and successful copy;
and both operations returning failure, with the original pointer, metadata
and bytes intact. The adjacent guard is either a mapping already present or a
private MAP_FIXED_NOREPLACE reservation; no pre-existing mapping is replaced.
No process outside the fixture is restricted or changed.

Optional timing: run `python3 tests/realloc-pages/run.py --old OLD_OUT --new NEW_OUT --musl MUSL_PREFIX` (native Linux x86-64;
a matching static glibc development environment is needed for that comparator).
On the recorded host with 15 randomized, pinned-CPU rounds, the 1/4/16 MiB
source cases had old A/A medians of 368/382, 1995/2137 and 9138/9622 µs.
The new path measured 12.6, 26.9 and 62.6 µs; musl 12.6, 31.3 and 66.0 µs;
glibc 2.41 248, 1171 and 6800 µs. Source bytes were pre-touched and checked,
but first touching newly added pages is outside the measured operation.
Small control (128 B) was 110 ns on old and new. This is not a general
allocator speed or cross-host claim. Machine samples and hashes: observed.jsonl.
