# 0158: Prove the network byte-order result at the C entries

**2027-01-01 · Adopted**

[POSIX byte-order conversions](https://pubs.opengroup.org/onlinepubs/9799919799/functions/htonl.html)
return the value in the requested order and define no errors. musl 1.2.6's
four `src/network/{htonl,htons,ntohl,ntohs}.c` bodies choose the swap when
the lowest-address byte of a native integer one is one. Both supported
C targets are little-endian and the unit checks that target property.

State the result as a relation between the host value and the wire
object's octets in increasing address order. `hton*` encodes a host
value; `ntoh*` returns the unique host value represented by the input
octets. There is no caller premise, no write, and no new trusted leaf.
Keep the existing executing swap and prove all four C entry results from
its lane guarantees. An integer swap formula or a round trip alone was
not used as the public result contract.

Each control flips a bit in the live operand to the swap and must fail
at the entry's network-order postcondition. The independent C test in
`tests/byteorder/fixture.c` examines the stored bytes and inverse calls,
using distinct native symbols in the static and PIE tests against musl.
Check whole objects against `1ad03548c90a02d3b8dc277a211efc53b4cf93a80ed94fef2e7fcf47a269471a`.
