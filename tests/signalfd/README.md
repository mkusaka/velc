# Native Linux signalfd

Run make signalfd (also part of static-tests) with the pinned offline musl
toolchain. The same C object is linked statically against both runtimes
and one immutable PIE is run under both owned interpreters. Both true kernel
syscall routes run in each arm. For the old-kernel route a disposable
forked child installs a filter limited to returning ENOSYS for signalfd4;
unmodified musl and velc then invoke the real legacy signalfd syscall and
fcntl. No test mocks either library result or requires privileges.

Each child blocks two signals it owns, only sends signals to itself,
updates its own mask and descriptor, checks ready and empty reads, short
record behavior, fields, errno/CLOEXEC/NONBLOCK, invalid flags/FD and
legacy's ignored unknown flag, then closes and restores its signal mask.
No external PID, existing descriptors, or global signal disposition changes.
C/C++ SDK objects compare byte-for-byte against pinned musl.

The actual register plan and mask length, signed values, errno routing
and legacy option decisions are machine checked. Wrong mask length must
fail proof before compilation. Native proof and ordinary objects match.
Kernel delivery and C pointer lifetime remain trust boundaries. On legacy
kernels, flag-setting follows musl's best-effort post-creation fcntl and is
not atomic with FD creation; use normal signalfd4 for atomic flags. No
dedicated original libc-test functional signalfd case was found.
