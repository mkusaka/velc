# Native fopencookie

Real GNU x86-64 by-value callback ABI on an opaque native FILE. The caller
owns the payload and keeps it alive until its close callback returns;
velc owns the handle and byte buffer. Close is attempted once even if drain
fails. Missing read/seek/close and missing write (stock musl discard)
are handled without delegating to an underlying descriptor. The callback
position is a signed 64-bit C off_t; append mode leaves callback positioning
to the owner, as the pinned musl implementation does.

The parity gate uses in-memory callbacks only and the same SDK C object
against pinned musl and native static/owned interpreter. fault.c covers the
failure of the one allocation, a failed flush, which drops the output as in
musl, short writes, error and descriptor absence, and runs with musl too. Only
velc runs the callback that says it read more than it was asked for: musl
overruns its buffer then, velc gives an error and nothing read. The random
sequences of tests/aarch64/stdio compare the schedule of the callbacks.
Reentering the same FILE from its callback is not supported. No pinned
libc-test driver directly exercises fopencookie.

Publishing a cookie disables lock elision for the process. One locked
operation, such as `fputc` or `fseek`, keeps the stream across its callbacks,
the FILE updates after them and further callbacks. Teardown is not one such
operation: `fclose` drops its flush guard before it takes the close guard, and a
failed `freopen` drops its guard before it calls `fclose`. Neither gives up a
lock that the caller already owned. `tests/aarch64/threads/cookie_lock.c`
checks first creation, creation after a join, recursive ownership, joining a
nonblocking peer inside the callback and a write followed by a seek.

A callback must not wait for a peer that needs a lock it holds. A blocking
`flockfile` followed by a join inside the callback timed out on musl 1.2.6
and glibc 2.41, both on first creation and after an earlier join. The same
dependency arises when a callback that runs in `fflush(NULL)` or at `exit`
joins a peer opening another stream: velc and glibc hold the registry in these
two, whereas musl completed that case. `fflush` of one stream does not take it.
Exiting the thread from the callback or never returning bypasses normal
release. The regression tests use nonblocking attempts, not timeouts, as
their oracle.

The cookie mode scanner shares the verified first-NUL traversal with the
internal mode-flags helper, but projects only read/write access. It accepts
r, w, or a first and tolerates suffix bytes; plus enables both directions.
An empty mode is accepted, as in musl. Ordinary fopen parsing is unchanged.
The new same-object fixture exercises callback access and invalid nonzero
leads with read-only page guards, including long suffixes.
At ordinary process exit, a cookie with pending output now gets the
pinned NULL, zero-length callback only after the pending write completes.
Empty buffers and short/failed writes receive no tail callback. A failed
tail is recorded as a stream error without changing exit progression.
This does not change fflush/fclose or expose the private musl exit ABI;
terminal locking, registry lifetime and input-state behavior are not
claimed equivalent. A forked fixture owns its memfd, callbacks and
redirected output. It compares atexit, payload/zero callbacks, unread
seek, observed errno and the final shared offset, and separately locks
in the existing ordinary flush/close policy.
