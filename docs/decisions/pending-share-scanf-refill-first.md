# Try sharing the first read after a scanf refill

**2027-01-02 · Trial in progress**

Keep the existing in-window byte read inline. On exhaustion, share one
cold body for the existing refill and the following byte read. The
`Reader` invariant makes the slow branch an exact exhaustion check; the
refill contract, old loan lifetime, consumed-byte count, EOF and error
handling are unchanged. The string scanner does not call the new body.

Retain the wrong incomplete-window refill proof control. Compare FILE
and string scanners (including the shared wide FILE path) on both CPUs
and layouts. Cookie inputs with small chunks exercise boundary refills
and the unread byte after a floating conversion. No new trust.
