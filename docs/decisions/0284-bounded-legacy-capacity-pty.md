# 0284: Native legacy capacity and PTY names

**2027-01-02 · Adopted**

Compare Linux LP64 entry bodies with musl 1.2.6 `src/conf/legacy.c`
and `src/misc/{pty,ptsname}.c`. The capacity wrappers must select the four
native `sysconf` identifiers and return the delegated long or narrowed int
without changing its errno. No `sysconf` implementation claim is made.

The static PTY name adapter checks first use and arbitrary prior contents,
all delegate errors and prefix writes, and the complete 22-byte call
capacity. The reentrant entry checks the native ioctl, every nonnegative
Linux PTY number, null or writable output, and the snprintf-style prefix,
NUL, ERANGE, and caller frame. ELF checks tie `ptsname_r` to its hidden entry.

As a reserve name, `isastream` from musl `src/legacy/isastream.c` asks
for `F_GETFD`, which consumes no variadic argument. Check the fixed native
prefix, success and failure, and errno from the `fcntl` dependency.

The standard native gate, C ABI and caller ownership assumptions in
`docs/assumptions.md` apply. Do not promote the trial until the native
positive and wrong-body checks reach the intended properties on both CPUs.
Wide standard-stream wrappers are deferred: musl's dynamic list exposes
`stdin` and `stdout`, and an adapter check using only the private static
streams would not establish equivalence under data interposition.
