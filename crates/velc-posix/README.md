# Native x86-64 Linux POSIX time and filesystem subset

Static archive only. libc pointer types assume Linux x86-64 LP64 and the
SysV C calling convention. Do not put this object in velc's DSO: it calls
velc's own thread-local `__errno_location`, requiring the static CRT.

The standard public names in this slice are: clock_gettime, clock_getres,
clock_nanosleep, nanosleep, gettimeofday, time; stat, lstat, fstat, fstatat,
utimensat; readlink/readlinkat; access, chdir, chmod, umask; mkdir/mkdirat/rmdir,
rename/renameat, link/linkat, symlink/symlinkat, and truncate/ftruncate.
The __clock_gettime, __clock_nanosleep, __fstat, __fstatat definitions are
hidden with corresponding public weak aliases as in the tested musl archive.

## Evidence and integration

Run `make static-tests audit` from the project root after the local tools and
exact reference are available. The tests link a single compiled C input with
both the reference and the actual static archive. They check native
structure layouts, ELF binding, names/metadata and actual executable output.

Verus checks syscall error-window arithmetic, stat/clock route selection, zero-length
readlink request/result adaptation, timeval conversion range/rounding, and
utimensat fallback input normalization. Verus does not prove the raw assembly,
kernel syscall effects, pointer provenance and contents supplied by callers,
system clock/time granularity, or the kernel's initialization of the native
stat/time fields. ABI assertions are compile-time C/Rust checks, not a proof
of full ABI compatibility.

## Limits

- Musl baseline is **v1.2.6**, commit
  `9fa28ece75d8a2191de7c5bb53bed224c5947417`. Native Linux x86-64 only
  (not x32/time32).
- clock_gettime takes the syscall, not vDSO. Behavior and performance may
  differ under syscall filters/blocked clock access. When underlying
  CLOCK_REALTIME fails completely, time/gettimeofday report a real error
  instead of relying on uninitialized buffer values.
- There is no pthread cancellation around blocking calls. The kernel
  handles interrupted nanosleep and remaining-time pointers, but the
  differential test does not install a signal handler or test EINTR.
- Native fstat retries newfstatat on applicable O_PATH descriptors; the
  very-old-kernel /proc/self/fd fallback if AT_EMPTY_PATH is unsupported
  is not implemented. fstatat requires a valid C path and does not target
  Linux-specific NULL AT_EMPTY_PATH; use an empty C string.
- The normal kernel path of utimensat is exercised. Its old-kernel
  futimesat/utimes fallback and time syscall old-kernel fallback are not
  forced by the smoke test. No old-kernel compatibility claim.
- This is neither a drop-in libc nor complete POSIX/filesystem/time parity.
