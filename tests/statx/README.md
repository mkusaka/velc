# Linux statx

Run make statx (also part of static-tests) using the normal pinned refs.
A single C object is used for static or an owned PIE (one immutable
executable) against the candidate and pinned musl. The fixture uses only
an exclusively created/unlinked regular file and a symlink with a known
missing target, in a private cwd. It checks the native type/size/three times,
device fields, descriptor-empty path, link behavior, failed-call storage
preservation, and layout/constants from strict C/C++ SDK objects.

For the legacy branch a separate library member is rebuilt after injecting
ENOSYS at the one native statx syscall only. The untouched fallback uses
real fstatat on the same private fixture and verifies zero bytes for legacy
unsupported attributes, mount/direct I/O data and birth time. It is not an
old-kernel system test and the injection is not built into production. A
second EINVAL-vs-ENOSYS mutation must fail Verus before generating an object.
Ordinary and proof-built release objects are byte-identical. Proofs address
the route, mask, errno and dev_t split; raw C pointers and kernel metadata
remain trusted.
