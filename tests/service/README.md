# Native service-name and port lookups

Run make service (also static-tests), using the pinned offline musl toolchain.
The four native APIs are getservbyname/getservbyport and their reentrant
variants. Iteration is intentionally absent: pinned musl's getservent always
returns NULL and its set/end service iterator functions are no-ops. This is
a local /etc/services parser, not DNS, NSS, user accounts, or network traffic.
The non-reentrant calls use distinct static buffers (16 and 32 bytes) and
require serialized access to their borrowed results.

The same fixture C object runs against static pinned musl and velc; linker
wrappers redirect both implementations' service opens to the same read-only
synthetic table and reject every other path. The matrix isolates alignment,
buffer lengths, numeric inputs, protocol/alias matching, high port bits,
byte order, late partial publication, error errno policy and separate static
buffers. The same separate PIE runs under both owned interpreters unchanged,
but tests only numeric or invalid/tiny-buffer branches: opening a file or
socket is denied in that child after loader startup. Hidden musl stdio opens
are not dynamically interposable; no claim of successful synthetic-table
PIE coverage is made. C and C++ GNU/BSD/POSIX SDK objects compare bytewise.

The proof covers the actual whole-token name/alias scans, bounds/aligned
pointer-slot and NUL room decisions, port byte swap, open error classification
and TCP-to-UDP retry. Wrong buffer size and wrong retry mutants must fail
before object production. C pointers, raw IO and native strtol/strtoul are
explicit boundaries. No claims about concurrent use of static outputs or real
site configuration are made.
