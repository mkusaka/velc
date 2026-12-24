# Linux LP64 legacy ulimit
Pinned musl v1.2.6 ulimit.h exposes unconditional UL_GETFSIZE=1 and
UL_SETFSIZE=2 with one fixed int and an optional long. Only command 2
uses the second integer register. Read and other commands query
RLIMIT_FSIZE and return floor(soft bytes/512). For a set, modulo-2^64
multiplication by 512 preserves musl's unsigned C conversion even on
negative and extreme long values, only the soft member changes, and
the current hard limit is passed unchanged. Native setrlimit owns
kernel validation and errno. A failed getrlimit returns -1 with the
existing errno; the pinned C instead can read uninitialized storage on
that path, so it is not executed as an oracle there.

Both pinned and velc share each C test object. The preserved PIE is run
with each owned interpreter. The live case changes only a disposable
forked child's RLIMIT_FSIZE: its temporary hard limit is no higher
than its inherited bound, its starting soft bound is lowered, all
successful changes lower it further, and the parent measures its own
limits unchanged. Nothing is written by the capped child. Without a
sufficient inherited bound or permitted child set, the default gate
does not claim success (optional REQUIRE_REAL=0 labels a skip).

A separate static injected fixture uses a self-local syscall filter to
trap underlying resource reads and writes. It tests conversion/argument
and hard-limit preservation, ignored unknown commands, return status
and errno without touching resource state. The velc-only fault test
declines uninitialized data and does not call the setter. Two executable
proof mutants fail before object output. The arithmetic proof checks
actual code for the whole signed LP64 domain; compiler/SysV va_arg
interpretation, limit storage, kernel state updates and errno effects
remain explicit trust boundaries.
