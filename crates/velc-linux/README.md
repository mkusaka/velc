# Static Linux extension scope

Run `make static-tests` after bootstrapping the pinned toolchain and reference.
The identical C input object must link directly to both runtimes and produce
the same exit 27, stdout and stderr. No dynamic dependency is permitted.

Verus proves numeric Linux errno conversion, preflight/remapping on mmap,
the exact native mprotect page cover and overflow guard, fcntl route/flag
selection, cwd result range, bounded component/slash/backtracking scans,
root and symlink-cycle/splice windows, long limit conversion, and the
affinity mask bit-count arithmetic. The compiled impl uses those helpers.
Kernel effects, C buffer/pointer provenance, the closed-world static CRT
state, asm variadic/register shims, and whole-filesystem canonicalization
are trusted or tested, not formally proven. Array move operations use
the verified numeric windows; raw ELF ownership is independently audited.

## Scope gaps

- Cancellation and hostile/alien libc state are unsupported. Static
  single-thread targets only. mmap/munmap omit musl's __vm_wait hook
  (single-thread no-op); mappings and protection remain kernel operations.
  Numerical mprotect overflow is rejected rather than wrapping.
- sysconf is a real, documented subset: _SC_ARG_MAX, _SC_CHILD_MAX,
  _SC_CLK_TCK, _SC_NGROUPS_MAX, _SC_OPEN_MAX, _SC_STREAM_MAX,
  _SC_TZNAME_MAX, _SC_JOB_CONTROL, _SC_SAVED_IDS, _SC_VERSION,
  _SC_PAGE_SIZE, _SC_2_VERSION, _SC_2_C_BIND, _SC_IOV_MAX,
  _SC_THREADS, _SC_THREAD_SAFE_FUNCTIONS, _SC_GETGR_R_SIZE_MAX,
  _SC_GETPW_R_SIZE_MAX, _SC_LOGIN_NAME_MAX, _SC_THREAD_STACK_MIN,
  _SC_THREAD_THREADS_MAX, _SC_NPROCESSORS_CONF, _SC_NPROCESSORS_ONLN,
  _SC_ATEXIT_MAX, _SC_NZERO, _SC_XBS5_LP64_OFF64,
  _SC_CLOCK_SELECTION, _SC_CPUTIME, _SC_MONOTONIC_CLOCK,
  _SC_SYMLOOP_MAX, _SC_V6_LP64_OFF64, _SC_HOST_NAME_MAX,
  _SC_MINSIGSTKSZ, and _SC_SIGSTKSZ. It does not advertise thread
  support, and still-unsupported names not listed here receive EINVAL.
- realpath assumes a reachable absolute cwd for relative arguments and
  modern Linux with O_PATH. It does not close filesystem TOCTOU races.
  Some length/errno edges of musl's relative traversal are different:
  the implementation bounds the absolute prefix and concatenated pending
  suffix, and does not attempt musl's relative-before-getcwd behavior
  in unlinked cwd or its exact preservation of unspecified errno on success.
  Unsupported/malformed buffers and old-kernel/filtered variants are not
  compatibility claims.
- Musl reference v1.2.6, commit 9fa28ece75d8a2191de7c5bb53bed224c5947417.
