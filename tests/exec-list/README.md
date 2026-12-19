The list interfaces capture the four unnamed GP registers and then consume
stack argument pointers. The actual executable fill is proven to preserve
every pointer in order, argv[0] and the terminating null. The raw pointer list
must have its C sentinel; no bound on invalid C object access is promised.
Up to 16 vector slots stay on the stack. Larger vectors use anonymous Linux
mappings directly (not malloc); failed allocation returns ENOMEM. A failing
exec releases that mapping without disturbing errno. Musl instead uses a VLA.
This test does not imply that application-level environment writes are safe
concurrently with execvp's PATH search, or that all of execvp is proved.

The FD interface uses execveat(AT_EMPTY_PATH), falling back only for ENOSYS
using the previously verified /proc/self/fd decimal representation. The legacy
kernel branch maps ENOENT to EBADF as pinned musl does. Native tests only launch
their own test runner. Disposable children simulate execveat unavailability, or
ENOMEM on mmap; the surrounding process/kernel configuration is unchanged.
