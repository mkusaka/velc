# Linux x86-64 date templates and millisecond wall clock

getdate reads the process DATEMSK filename through native stdio in 99-byte
fgets chunks; it shares the existing owned C/POSIX/C.UTF-8 strptime parser.
A template succeeds only on full consumption. The static tm object keeps
mutations across attempts and calls, and successful calls leave getdate_err
unchanged. This follows the pinned implementation; no clock-based filling
of unspecified tm fields and no additional error codes are invented.
Callers must serialize accesses to the retained result and error objects.
Thread cancellation is not implemented by the native runtime and no
compatibility is claimed for calls under cancellation.

ftime uses CLOCK_REALTIME, truncates nanoseconds to milliseconds and writes
zero timezone and DST fields without modifying padding. A clock failure
returns -1 without writing: the pinned source does not check clock failure
before accessing its timespec, so no claim is made for that case.

Tests use private freshly generated files, including blank/unmatched,
multiple lines, a longer line and a directory read error, never existing
ambient DATEMSK paths. They compare actual copy-relocated getdate_err,
independently bracketed realtime, and static syscall/open wrappers for
exact known clock values and an ENOMEM open result. The modeled properties
are parser acceptance, error selection and the projection arithmetic; raw
pointers, I/O and clocks are trust boundaries.
