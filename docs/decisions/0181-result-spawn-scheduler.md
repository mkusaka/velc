# 0181: Prove the unsupported spawn scheduler options

**2027-01-01 · Adopted**

Pinned musl 1.2.6 `src/process/posix_spawnattr_sched.c` returns ENOSYS
from all four scheduler attribute getters and setters. It neither
accesses the pointers nor sets `errno`. State the shared ENOSYS result
and prove the constant bodies are non-unwinding with no invariant
access. Keep their original independent C entry symbols and code. Verus
refused the first public contracts because they named a private constant;
the shared constant is now visible to Rust clients but emits no C symbol.

A wrong version changes each live return from ENOSYS to success. Check
native layout, distinct entries and untouched outputs with the existing
spawn and collation-entry fixtures on the combined result-F tip. The
prior Arm Kani checks do not close the x86-64 result rows.
