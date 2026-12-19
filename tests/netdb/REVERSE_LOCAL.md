Only reverse hosts record parsing changes: column-zero address token,
C ASCII whitespace including VT, then the raw nonempty canonical name
of at most 255 bytes. Existing forward lookup, service parsing,
address scope/mapping and local FD paths do not change. The existing
bounded line and NUL filtering remain; this is not a claim of parity
for malformed or overlong records. The pure verified span scanner
establishes disjoint bounded ranges and maximal delimiter runs;
C/FD/hardware address parsing remains outside the theorem.

Run reverse-local.sh NATIVE_CORE MUSL_LIB for the same-object static
comparison. Every input has a matching owned fallback record, wrappers
route only synthetic /etc/hosts and deny unexpected opens, and the
fixture kills network syscalls. The caller's output immediately precedes
an inaccessible page. No shared-interpreter replay is claimed: static
--wrap does not safely control private DSO internals. The mutation gate
rejects omitted VT and one-byte relaxed span bounds without creating
objects.
