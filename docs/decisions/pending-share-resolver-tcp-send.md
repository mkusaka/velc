# Try one resolver TCP send setup body

**2027-01-02 · Trial in progress**

The `getaddrinfo` attribution has no separate `send_parts` body even
though DNS-over-TCP Fast Open and subsequent writes both use it. Keep
one verified wrapper for both callers rather than duplicating the
slice and `sendmsg` header setup. No change to byte ranges, flags,
address, raw syscall, cleanup, cancellation or symbol contracts.
Measure the actual native closures first. This is separate from the
refused name-copy trial; the target is message setup, not text copying.

The wrapper outline shifts 64 B from text into unwind on x86-64
(53311185334), so neither layout saves file-backed bytes. All 3,314
source-map rows are identical. Leave caller-specific slicing in place
and outline just the existing header and raw-send body. Its safety
premise and proof boundary are unchanged.
