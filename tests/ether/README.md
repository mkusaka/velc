# Memory-only Ethernet/IPv6 compatibility
Scope: Linux x86-64 musl 1.2.6, four Ethernet address parse/format entry points
and the two IPv6 address constants. No interface/device access, address
discovery, DNS, host databases, lookup stubs or protocol operations. The new
Ethernet SDK headers cover the address/header records and four entry points,
not the complete Linux Ethernet/ARP constant inventory.

Parser: each field uses native base-16 strtoul and tests the actual resulting
pointer/numeric value, so signs, prefix and ASCII whitespace quirks and empty
colon-delimited fields are retained. Failures do not write the destination;
errno is exactly the underlying conversion's effect. Formatter uses uppercase
hex and the same serialized write order as the pinned implementation, including
the transient terminator on each field (matters for valid overlapping storage).
The non-reentrant functions return separate static areas as in the reference;
external exclusion of concurrent access is required.

Verus checks actual octet range/admission, colon and terminal-NUL decisions,
uppercase digit reconstruction and six output-slot bounds. It does not prove raw
C memory ownership, thread lifetimes, full strtoul refinement here, or compiler
ELF data layout. Those boundaries are explicit. The ordinary object must equal
the verifier-emitted object. Two real mutations reject changed octet admission
and shifted formatter slots before object emission.

From the project root with the pinned reference/toolchain installed:

    tests/ether/check.sh target/velc
    tests/ether/proof-negative.sh

The same pinned-musl C input object is used for reference/native static and
owned PIE runs, with 65,536 canonical address roundtrips, 4,096 generated parser
inputs, 21 focused malformed/edge inputs, and both constants and caller/static
memory observations. Strict SDK C11/C++17 compile checks and exported strong
function/data metadata checks are independent of output bytes.
