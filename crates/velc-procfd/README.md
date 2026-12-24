# Process and descriptor compatibility (Linux x86-64)

Exports flock, getpriority, setpriority, ttyname_r, vfork and wait3 without
a host libc. Kernel priority success values 1 through 40 are translated to
the POSIX range 19 down to -20; a successful -1 does not set errno. ttyname_r
checks that the procfs name still refers to the descriptor's device and inode.
The native vfork trampoline preserves the return PC while the parent is
suspended; in the child callers must follow vfork's exec/_exit restrictions.

Five machine-checked routines cover raw error decoding, priority inversion,
decimal FD steps, output capacity, and device/inode equality. Kernel state,
assembly, C lifetime, errno and syscall binding are outside those proofs.
wait3 forwards to wait4; it has no whole-function machine-checked proof.

tests/procfd/smoke.c builds once and links with each candidate and musl.
Only a fixture-owned path and private pseudoterminal are used; successful
priority changes are deliberately not exercised. vfork execs the test
binary itself and the parent checks its exact child's exit status.
