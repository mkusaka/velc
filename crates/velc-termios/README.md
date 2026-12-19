# Native Linux x86-64 termios and PTYs

The POSIX termios structures are native musl LP64: public termios 60 bytes,
4-byte alignment, control character array begins at offset 17, speed fields
at 52/56, and winsize 8 bytes. Linux TCGETS writes only its 36-byte structure
prefix. The SDK flag constants are from pinned musl v1.2.6 (9fa28ece…);
license notice retained in the private integration. PTY helpers have the
native weak/default ptsname_r and hidden strong __ptsname_r relationship.
The utmp header exposes only login_tty; accounting API is not implemented.

Native tests allocate their own PTY, run an isolated child to check
session/group and controlling tty behavior, and do not open host terminals.
All 65536 low speed encodings and 32 high/single-bit selectors are compared
for each of three setters, including unchanged state/errno on invalid
inputs. The mask tests cover every bit, and native round trips cover
winsize, raw state, flow, flush, drain, names and forkpty. Exact two-sided
digest 0288927a4ed5f395. Verus checks deployed baud/mask, ioctl routing,
name-buffer and fork handshake result decisions; wrong baud shift is
rejected before output. The actual Linux syscall, pointers, kernel signal
semantics and concurrent object ownership remain trusted.

grantpt intentionally performs no userspace reassignment on Linux devpts,
matching pinned musl; devpts initializes ownership and access policy.
tcdrain does not implement musl pthread cancellation machinery. forkpty
assumes fork-safe state and does not synchronize unrelated concurrent
fork-without-exec calls; only the new child acquires its own terminal in
the fixture. login_tty does not request forceful terminal takeover.
