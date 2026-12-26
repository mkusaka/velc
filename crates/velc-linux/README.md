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

- Cancellation and hostile/alien libc state are unsupported.
- munmap, mmap with MAP_FIXED and mremap with MREMAP_FIXED wait as in musl
  until no thread is in the last part of a shared barrier or in the unlock of a
  shared robust mutex (`velc-lock/src/vm.rs`). Mappings and protection remain
  kernel operations.
  Numerical mprotect overflow is rejected rather than wrapping.
- sysconf answers every name as musl does.
- realpath assumes a reachable absolute cwd for relative arguments and
  modern Linux with O_PATH. It does not close filesystem TOCTOU races.
  Some length/errno edges of musl's relative traversal are different:
  the implementation bounds the absolute prefix and concatenated pending
  suffix, and does not attempt musl's relative-before-getcwd behavior
  in unlinked cwd or its exact preservation of unspecified errno on success.
  Unsupported/malformed buffers and old-kernel/filtered variants are not
  compatibility claims.
- Musl reference v1.2.6, commit 9fa28ece75d8a2191de7c5bb53bed224c5947417.
