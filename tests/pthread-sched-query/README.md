# Read-only pthread scheduling query contract

Run `bash tests/pthread-sched-query/check.sh target/velc` and
`bash tests/pthread-sched-query/negative.sh target/velc` after the native build.

The same C object uses fixed musl v1.2.6 or velc in static, static PIE, and two
dynamic-provider arms. It checks main and worker querying themselves and
each other while both are alive, using only current policy and priority
reads. Linux read-only calls are the oracle; the pinned POSIX sched_getparam
and sched_getscheduler wrappers intentionally return ENOSYS. Successful queries must preserve errno and the application's signal
mask; output neighbors remain unchanged. No scheduling setters, priority
changes, policy changes, or affinity changes are used.

Verus checks the executable syscall request builder: the selected TID, the
appropriate opcode, the use of a parameter pointer only for the parameter
query, and zeroed unused words. The unchanged TCB lifetime and lock
protocol, kernel writes, and success/error behavior of syscalls are outside
this word-construction theorem. The negative changes the TID word to zero
and requires rejection before any object can be produced.
