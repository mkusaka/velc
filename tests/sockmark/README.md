# Linux sockatmark
The genuine x86-64 ioctl SIOCATMARK wraps an aligned native int output.
A negative ioctl status maps to -1 without replacing the underlying
errno. Success returns that written integer as-is. Linux is responsible
for the out-of-band mark state; this is not new protocol or remote
socket functionality. Verus checks the actual success/error selection,
and two real mutants must fail before emitting a machine object.

The live fixture checks EBADF and pipe ENOTTY, owned anonymous UNIX
socketpair behavior against direct ioctl, then a tiny normal/urgent
receive on its own 127.0.0.1 ephemeral TCP pair. It verifies both ends
and local/remote ports before any messages, never listens on a network
interface or connects to unrelated endpoints, and is time-bounded.
A readable urgent byte and the actual 0 -> 1 -> 0 sequence are required.
The pinned/static ELF and owned PIE share the same C object; the PIE
is unchanged across both providers. If loopback urgent transport is
blocked, the default gate fails 77. REQUIRE_REAL=0 permits separately
reported matching absence of live positive evidence only. Synthetic
success/error cases use static linker interposition and deliberately
an invalid descriptor, and are not counted as live positive evidence.
