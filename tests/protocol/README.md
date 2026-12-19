# Native protocol compatibility

Run make protocol (also part of static-tests). This component uses the
fixed musl 1.2.6 protocol table, not /etc/protocols or any ambient data.
Both static programs and the unchanged owned PIE compare the full ordered
table, exhaustive numerics -1 to 256, every canonical name, case and
non-ASCII misses, unchanged errno, stable borrowed result storage and
the observable cursor/last entry after hit, miss, reset and exhaustion.
The gates match Linux x86-64 GNU/POSIX C and C++ SDK objects and check the
five exact new exports and the only undefined reference (native strlen).

Verus proves the actual byte comparison, first-match name/number searches,
cursor progression and published-result control. Two real mutations must
be rejected before generating an object. The constant certificate checks
strict ID ordering and NUL-terminated names. The static borrowed result
and cursor are serialized by the caller as required by the non-reentrant
interface; returned name bytes are read-only. No DNS, network, NSS,
ambient filesystem, service-table iteration or other libc is involved.
