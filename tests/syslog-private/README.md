# Native Linux x86-64 syslog, confined provider tests
Pinned musl v1.2.6 facility/mask defaults, bounded copied ident, timestamp
in built-in C time format, PID option, datagram framing and preserved
format-time errno for %m. LOG_NDELAY opens the Unix datagram immediately;
otherwise the first accepted message does. The fixed 1024-byte frame
retains pinned truncation/newline behavior; console and stderr receive
the suffix without the priority/timestamp. An actual failed send can
reconnect on the four pinned errno values, optionally fall back to the
local console with LOG_CONS and duplicate to stderr with LOG_PERROR.
This is local Unix logging: no IP streams, DNS, syslog configuration
changes, daemon startup, or alternate host/broker behavior.

Production can connect to /dev/log and (if requested and necessary)
open /dev/console. No test does either. The same original fixture C
object links pinned musl and static velc with exact privately audited
linker wrappers: send writes to an already-created anonymous local
socketpair (or to a labelled private-pipe transport when the option
is unavailable); time and PID are fixed; wrappers check exact requested
path bytes, input flags and connection count. A child-local syscall
filter traps actual socket/connect/sendto/sendmsg/open/openat/creat
before any logging, and denied filter installation exits without
testing. Console and stderr bytes go only to private pipes. No external
daemon, actual terminal or system paths are opened. The owned PIE
release artifact is checked for symbol ownership. One unwrapped PIE runs mask
changes, deferred open, rejected messages and close under both interpreters,
with transport denied. Positive DSO transmission is not claimed. ELF strong/weak and C/C++ SDK
checks are separate.

Logger state uses a futex-protected process-local lock; normal fork
takes that lock before allocator gates and releases it in both views.
The fixture checks one ordinary fork after log use. Fork while a send
is blocked and general cancellation are not claimed as verified.
SYSLOG is not an async-signal-safe API; _Fork/vfork child use before
exec remains outside that contract. Existing private cancellation-mode
metadata is saved/restored, not a public pthread cancellation feature.
The proof covers the actual frame size and slice indices, priority/mask
and retry decisions, not the kernel, formatter effects, descriptor
lifetime, or concurrency as a whole.
