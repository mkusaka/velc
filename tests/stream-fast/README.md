# Native stdio locking and character buffer gates

Ordinary calls reuse the kernel TID in the existing x86-64 native TCB.
Startup, pthread clone, and fork establish or update it; the final-thread
exit case with a cleared slot falls back to gettid. Locks carry a waiter
tag, so only a contended release attempts a wake. A nested ordinary guard
borrows ownership without changing the explicit flockfile count. File
races across an abandoned lock, direct foreign clone/TLS manipulation,
async-signal-unsafe stdio, and non-async-safe work after multithreaded fork
are not supported. The gate tests Linux native static and owned ELF with
an unchanged C object. It contains overlap, recursive operations,
lifetime reuse, last-thread ordinary exit and valid wide I/O.
The character fast paths operate on initialized per-FILE cache or
checked buffer space. Fallbacks keep the same orientation, EOF, readv,
pushback and line flushing behavior.

Optional Linux syscall-attempt probe syscalls.c uses a one-task seccomp
trap: it emulates gettid with the actual task ID obtained before arming
and noncontended FUTEX_WAKE_PRIVATE with a return of zero. This counts
attempts without modifying the ABI implementation. It is not a timing
measurement and doesn't trap contention. It may require Linux UAPI
headers supplied by the host rather than the velc SDK.
