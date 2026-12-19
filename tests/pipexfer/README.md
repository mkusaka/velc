# Linux splice family gate

Run `make pipexfer` or use `tests/pipexfer/check.sh DIR` after the verified
filexfer object has been archived and linked into the owned libc.so. The gate
uses the pinned musl v1.2.6 toolchain/DSO from the normal offline refs. There
is no dedicated unmodified libc-test runtime fixture for these calls.

One C object is linked statically against each runtime. One PIE is executed
unchanged under both interpreters, with only the intended libc.so dependency.
Both programs create anonymous nonblocking pipes and exclusive regular files
in an isolated temporary cwd, unlinking the files immediately after creation.
The fixture checks two explicit offsets versus file positions, tee duplication
without drain, two borrowed iovecs and bytes after pipe duplication, empty
pipes, wrongly positioned offset, wrong descriptor, and errno preservation.
Pipe pages and data are private and small; the borrowed array stays immutable
until both pipes are drained/closed. The test does not donate pages, manipulate
pipe limits, or rely on SPLICE_F_MOVE actually moving pages. Devices and global
settings are not involved. C/C++ object equality verifies GNU declarations,
constants, iovec layout, and separate strict profile non-exposure.

Verus checks the executable Linux x86-64 argument forwarding (including both
offset positions) and reused errno policy. Swapping only the two offset words
must fail the actual proof before creating an object. The ordinary object
and proof-produced object are byte-identical. Kernel semantics, descriptor
ownership, raw caller-provided pointers and page lifetimes are trust
boundaries; the wrappers simply forward flags including SPLICE_F_GIFT.
