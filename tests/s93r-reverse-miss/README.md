The same C fixture runs with the fixed musl archive and with the candidate
on an immutable, empty, owned hosts file. For musl the DNS query is wrapped
to fail in process as an unreachable server does. For the candidate, which
sends its queries itself, a filter refuses sockets, so no name server can
be asked. No resolver packet is ever sent. Both runtimes must return
success and exactly match 96 canonical records, including result and
address pointers, errno, redzones and exact capacity.

Both also run the same controls of getnameinfo and gethostbyaddr_r. The
address itself is the answer unless a name is required, and an unreadable
hosts file is treated like an empty one.

A comment line is not a substitute for the empty pinned input: the
fixed reference's attempt to interpret the empty address can leave
EINVAL. It is an existing separate difference and is not normalized
or claimed as equal here. This is a static synthetic no-answer check,
not named-positive PIE, actual DNS or ambient resolver compatibility.
