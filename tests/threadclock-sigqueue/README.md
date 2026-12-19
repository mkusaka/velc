# Native sigqueue and pthread_getcpuclockid

Run make threadclock-sigqueue (also static-tests) with the pinned offline
musl runtime. The same C object is statically linked into both programs
and one immutable owned PIE is executed with both interpreters. A child
owns the entire fixture: it sends blocked signals only to its own PID
and checks exact raw mask restoration on successful and failed calls,
integer and pointer delivery via signalfd, a queued sigwaitinfo record,
sender PID/UID, queue code, errno and signal-zero validation. It queries
only its own live worker and itself, checking separately obtained TIDs and
usable kernel clock IDs. Clock timing/numeric thread identifiers are not
compared across processes. No process or scheduling control outside the
fixture and no external PIDs are used.

The C and C++ SDK structs/prototypes match pinned musl bytewise; both new
exports are strong/default just like the reference. Proofs concern real
queue metadata, signed syscall words, reserved-signal temporary mask and
modulo CPU clock packing. Wrong queue action and wrong thread-clock ID
mutants are rejected before producing any object. Ordinary and proof
objects are byte-identical. Raw SysV sigval transport, kernel delivery and
restoration, C object validity and borrowed TCB lifetime remain boundaries.
If initial mask capture fails, velc returns that error without sending,
rather than proceeding with an uninitialized saved mask as in the
unhandled reference path. The task ID is not pinned beyond the thread
lifetime. pthread_sigqueue is not a pinned musl API and is not added.
