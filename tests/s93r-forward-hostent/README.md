# Public local forward hostent

This is a bounded Linux x86-64 local-only implementation of the two
GNU/BSD reentrant forward entry points. The normal owned lookups use
numeric parsing first and the existing hosts policy second. These
entry points do not perform DNS. No public getaddrinfo or reverse
lookup policy changes; the existing hidden entry retains its
caller-supplied path / NULL numeric-only contract.

The actual entries share the verified family/width rule and actual
hostent writer (buffer alignment, conservative capacity threshold,
address/alias placement and failure projection). Foreign-pointer
validity, memory effects and actual resolver I/O are trusted. Partial
ERANGE publication is observed in the fixture, not a C-memory theorem.
Invalid pointers, NULL names, families other than AF_INET/AF_INET6,
multiple IPv6 ordering, DNS, ambient production input and positive PIE
are outside the reference comparison.

Run check.sh with a built candidate core (crt1.o, libvelc.a, libc.so).
The two static ELFs share one fixture object and compare across eight
alignments and capacity boundaries, including local IPv4/IPv6, 48
IPv4 addresses, aliases, numeric inputs, and an injected open failure.
Both use their native lookup through a guarded, immutable 0444 hosts
fixture; no socket or ambient DNS operation is permitted. The pinned
numeric parser leaves EINVAL on the named cases; the candidate retains
the previous errno. Both are independently asserted before comparing
the normalized fixture result. sdk.sh checks GNU/BSD declaration scope
and types against the fixed reference. negative.sh rejects an actual
wrong IPv6 width before any object emission.
