# Pinned pthread reference dispositions
These provide API/link compatibility with musl v1.2.6, not scheduler or
priority-protection support. The concurrency getter always returns 0. The
setter reports EINVAL for negative arguments, success for zero, and EAGAIN for
positive arguments. Neither mutex priority-ceiling API reads or writes its
arguments; both return EINVAL. No function changes errno.

```sh
tests/pthread-reference-disposition/check.sh target/velc
tests/pthread-reference-disposition/negative.sh
```

The same compiled C fixture exercises both static providers and the exact same
PIE under both interpreters. It checks initialized private mutexes, including a
locked mutex, signed extremes, a signed input sequence, errno, and unchanged
mutex/output bytes. C and C++ signatures are checked for default, POSIX, X/Open
and GNU profiles. ELF metadata compares strong, separate native definitions.

The actual signed setter decision is machine checked; a wrong positive-domain
error is rejected before object generation. The three constant dispositions
are classified as unverified. This test never changes scheduling, priority,
another process, or the host.
