# Native memory-only dn_comp
The pinned public ABI exposes dn_comp, not ns_name_compress. The input
is a dot-separated sequence of nonempty 1..63-byte labels, optionally
terminated by one dot; empty and "." describe the root. The name length
is capped at 253 bytes. No escape or case-fold conversion is performed.
The encoder uses the longest byte-equal suffix, preserving the first
hint on ties. Compression is only for distinct live buffers and prior
valid ordinary labels within one initialized packet prefix; the pointer
table has a base entry and NULL terminator. No invalid pointer-table
or arbitrary preexisting packet claims, no DNS requests or transport.

Exact-fit output is sufficient, including partial suffix reuse. Lookup
can use a terminated read-only hint table without a limit; insertion
needs a supplied limit and a spare terminator slot. Verifier covers
ordinary label/text ranges, bounded traversal, exact per-hint matching,
local wire bytes and extent, and insertion capacity. The caller's raw
pointer/extent/lifetime and final physical copy remain trusted.
