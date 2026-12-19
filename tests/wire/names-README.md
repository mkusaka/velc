This lane interprets only caller-owned, already-present wire name fields.
It does not construct or send packets, request DNS resolution, perform
lookups, choose nameservers, or provide a transport/backend. It parses
ordinary labels, termination, and references inside the same byte extent
and returns the consumed length at the original cursor. No output escapes
or presentation-name standards beyond the pinned observed ABI are claimed.

The executable Rust proof checks numeric reference offsets, present
octets before advancement, one monotonic original-wire cursor until
the first reference, a decreasing total work budget, copied ranges,
destination capacity including the terminating NUL, and terminating
output length on success. The caller supplies live readable same-allocation
pointers and a disjoint writable destination; physical write effects of
the bounded raw adapter, C provenance and errno TLS storage are trusted.
The proof does not give a claim of full reference equivalence for arbitrary
byte strings. On failed conversion, only ns_name_uncompress sets EMSGSIZE
and callers must treat the destination as incomplete.

The reference matrix uses only generated lower-case labels, root, simple
suffix references to preceding generated labels, capacities around a
successful name, and ordinary maximum-length names. It compares exact
returned lengths, partial-output observations, errno, and neighboring
memory. It does not create network traffic or use real domains/targets.
The fixture and SDK use true original objects with the native archive or
owned loader, pinned musl, no host fallback. The negative Verus harness
checks modified width of a reference, octet growth, and output cursor in
disposable copies only.
