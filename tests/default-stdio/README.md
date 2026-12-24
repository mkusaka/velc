Native default stdio now starts with 1024-byte stdin and stdout buffers and
unbuffered stderr. Default fopen/fdopen reserve the appended buffer with FILE
in a single allocation. The per-FILE terminal ioctl never replaces caller
errno. Stdout is initially line-buffered and tests the terminal on its first
actual write, so the first newline can appear even on a pipe before subsequent
lines are fully buffered. User-supplied buffer lifetime remains a C contract.
Existing ordinary close/fflush and descriptor-resync behavior is preserved;
the write implementation does not require copying musl's exact writev syscall
grouping or claim identical concurrent/nonblocking batching. No stream state
or allocation is added to the private unbuffered wide-string scanner.

The hidden ordinary-exit hook must be called after all process exit callbacks
and finalizers by the companion CRT. It is not a registered user atexit
callback and is not used by quick_exit or _Exit. Only a separate earlier
application exit hook might explicitly flush before quick_exit.

Fixture exercises default stdin/stdout/stderr over private pipes, normal close
and write buffering on an exclusive file, default fdopen in a private PTY and
pipe, normal callback and subsequent ordinary flush, and _Exit no-flush on
both real runtime linkages. On ABI profiles containing quick_exit it also
requires no flush on that path. Requires privately allocatable Linux PTY.
